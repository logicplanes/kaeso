use kaeso_update::manifest::{Image, Service, is_digest};
use serde_json::Value;

pub const CONFINED: &[&str] = &[
    "Privileged",
    "CapAdd",
    "CapDrop",
    "Devices",
    "DeviceRequests",
    "DeviceCgroupRules",
    "PidMode",
    "IpcMode",
    "UsernsMode",
    "UTSMode",
    "CgroupnsMode",
    "NetworkMode",
    "Binds",
    "Mounts",
    "VolumesFrom",
    "SecurityOpt",
    "Sysctls",
    "Runtime",
    "ReadonlyRootfs",
    "Tmpfs",
    "MaskedPaths",
    "ReadonlyPaths",
    "VolumeDriver",
    "PortBindings",
    "PublishAllPorts",
    "ExtraHosts",
    "Dns",
    "DnsOptions",
    "DnsSearch",
    "Links",
    "GroupAdd",
    "CgroupParent",
    "Ulimits",
    "Memory",
    "MemorySwap",
    "ShmSize",
    "OomKillDisable",
    "PidsLimit",
    "Init",
    "LogConfig",
];

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Refused {
    #[error("`{0}` is not a Kaeso image by digest")]
    Image(String),
    #[error("the new container would be named {found}, not {expected}")]
    Name { expected: String, found: String },
    #[error("the new container's HostConfig.{0} differs from the container it replaces")]
    HostConfig(&'static str),
    #[error("the container to replace has no HostConfig")]
    NoHostConfig,
    #[error("the compose runner's {0} is wider than it may be")]
    Runner(&'static str),
    #[error("the request body is not a JSON object")]
    Body,
    #[error("the request body names a field twice or in a form Docker would read differently")]
    Ambiguous,
    #[error("the new container's {0} is wider than any Kaeso service needs")]
    Wider(String),
    #[error("the new {0} is wider than any Kaeso network or volume needs")]
    Store(String),
    #[error("the bind mount of `{0}` is outside the install's folder, or writable")]
    Bind(String),
    #[error("{0} is not a call an update makes")]
    Call(String),
    #[error("files are copied only into a container that is not running")]
    Running,
    #[error("the volume `{0}` is not one a new container may use")]
    Volume(String),
    #[error("the network `{0}` is not one a new container may join")]
    Network(String),
    #[error(
        "on the network `{0}`, a new container takes only names and settings the install's containers have there"
    )]
    Shared(String),
    #[error("the container `{0}` is not one of the install's")]
    Foreign(String),
    #[error("the Docker filter cannot tell which install it belongs to")]
    Unknown,
}

const RUNNER_ALIAS: &str = crate::runner::ALIAS;

const CONFIG_FIELDS: &[&str] = &[
    "Hostname",
    "Domainname",
    "User",
    "AttachStdin",
    "AttachStdout",
    "AttachStderr",
    "ExposedPorts",
    "Tty",
    "OpenStdin",
    "StdinOnce",
    "Env",
    "Cmd",
    "Healthcheck",
    "ArgsEscaped",
    "Image",
    "Volumes",
    "WorkingDir",
    "Entrypoint",
    "NetworkDisabled",
    "MacAddress",
    "OnBuild",
    "Labels",
    "StopSignal",
    "StopTimeout",
    "Shell",
    "HostConfig",
    "NetworkingConfig",
];

const HOST_FIELDS: &[&str] = &[
    "Binds",
    "ContainerIDFile",
    "LogConfig",
    "NetworkMode",
    "PortBindings",
    "RestartPolicy",
    "AutoRemove",
    "VolumeDriver",
    "VolumesFrom",
    "ConsoleSize",
    "Annotations",
    "CapAdd",
    "CapDrop",
    "CgroupnsMode",
    "Dns",
    "DnsOptions",
    "DnsSearch",
    "ExtraHosts",
    "GroupAdd",
    "IpcMode",
    "Cgroup",
    "Links",
    "OomScoreAdj",
    "PidMode",
    "Privileged",
    "PublishAllPorts",
    "ReadonlyRootfs",
    "SecurityOpt",
    "StorageOpt",
    "Tmpfs",
    "UTSMode",
    "UsernsMode",
    "ShmSize",
    "Sysctls",
    "Runtime",
    "Isolation",
    "CpuShares",
    "Memory",
    "NanoCpus",
    "CgroupParent",
    "BlkioWeight",
    "BlkioWeightDevice",
    "BlkioDeviceReadBps",
    "BlkioDeviceWriteBps",
    "BlkioDeviceReadIOps",
    "BlkioDeviceWriteIOps",
    "CpuPeriod",
    "CpuQuota",
    "CpuRealtimePeriod",
    "CpuRealtimeRuntime",
    "CpusetCpus",
    "CpusetMems",
    "Devices",
    "DeviceCgroupRules",
    "DeviceRequests",
    "KernelMemory",
    "KernelMemoryTCP",
    "MemoryReservation",
    "MemorySwap",
    "MemorySwappiness",
    "OomKillDisable",
    "PidsLimit",
    "Ulimits",
    "CpuCount",
    "CpuPercent",
    "IOMaximumIOps",
    "IOMaximumBandwidth",
    "Mounts",
    "MaskedPaths",
    "ReadonlyPaths",
    "Init",
    "Umask",
];

const NEVER_SET: &[&str] = &[
    "Privileged",
    "Devices",
    "DeviceRequests",
    "DeviceCgroupRules",
    "PidMode",
    "UTSMode",
    "UsernsMode",
    "Cgroup",
    "CgroupParent",
    "VolumeDriver",
    "VolumesFrom",
    "Annotations",
    "Isolation",
];

// Docker's default capability set (moby oci/caps/defaults.go); every container without
// `cap_drop` has these, so adding one back never reaches past an ordinary container.
const DEFAULT_CAPS: &[&str] = &[
    "CHOWN",
    "DAC_OVERRIDE",
    "FSETID",
    "FOWNER",
    "MKNOD",
    "NET_RAW",
    "SETGID",
    "SETUID",
    "SETFCAP",
    "SETPCAP",
    "NET_BIND_SERVICE",
    "SYS_CHROOT",
    "KILL",
    "AUDIT_WRITE",
];

// Docker's default masked and read-only paths since 20.10 (moby oci/defaults.go). An explicit
// list without them unmasks /proc, and a writable /proc/sys reaches the host's kernel settings.
const MASKED: &[&str] = &[
    "/proc/asound",
    "/proc/acpi",
    "/proc/kcore",
    "/proc/keys",
    "/proc/latency_stats",
    "/proc/timer_list",
    "/proc/timer_stats",
    "/proc/sched_debug",
    "/proc/scsi",
    "/sys/firmware",
];
const READ_ONLY: &[&str] = &[
    "/proc/bus",
    "/proc/fs",
    "/proc/irq",
    "/proc/sys",
    "/proc/sysrq-trigger",
];

fn get<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    value
        .as_object()?
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v)
}

fn text_of(value: Option<&Value>) -> &str {
    value.and_then(Value::as_str).unwrap_or_default()
}

fn distinct(value: &Value) -> Result<(), Refused> {
    match value {
        Value::Object(map) => {
            let mut seen = std::collections::HashSet::new();
            for (key, inner) in map {
                if !key.is_ascii() || !seen.insert(key.to_ascii_lowercase()) {
                    return Err(Refused::Ambiguous);
                }
                distinct(inner)?;
            }
            Ok(())
        }
        Value::Array(items) => items.iter().try_for_each(distinct),
        _ => Ok(()),
    }
}

// Docker reads JSON field names without regard to case, and keeps the last of two equal ones,
// so a body is checked only when every name is plain ASCII and appears once in any case.
pub fn plain(body: &[u8]) -> Result<Value, Refused> {
    let value: Value = serde_json::from_slice(body).map_err(|_| Refused::Body)?;
    if !value.is_object() {
        return Err(Refused::Body);
    }
    distinct(&value)?;
    Ok(value)
}

fn canonical(value: &mut Value, names: &[&str]) {
    if let Some(map) = value.as_object_mut() {
        let renamed: serde_json::Map<String, Value> = std::mem::take(map)
            .into_iter()
            .map(|(key, inner)| {
                let name = names
                    .iter()
                    .find(|n| n.eq_ignore_ascii_case(&key))
                    .map_or(key, |n| (*n).to_owned());
                (name, inner)
            })
            .collect();
        *map = renamed;
    }
}

fn without_tag(name: &str) -> String {
    let bare = |last: &str| last.split(':').next().unwrap_or_default().to_owned();
    match name.rsplit_once('/') {
        Some((path, last)) => format!("{path}/{}", bare(last)),
        None => bare(name),
    }
}

const KAESO_IMAGES: &str = "ghcr.io/logicplanes/";

fn by_digest(reference: &str) -> Result<(), Refused> {
    let refused = || Refused::Image(reference.to_owned());
    if is_digest(reference) {
        return Ok(());
    }
    let (name, digest) = reference.rsplit_once('@').ok_or_else(refused)?;
    let name = without_tag(name);
    if name.is_empty() || name.ends_with('/') || name.contains('@') || !is_digest(digest) {
        return Err(refused());
    }
    let kaeso = name
        .get(..KAESO_IMAGES.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(KAESO_IMAGES));
    if kaeso {
        image(&Image {
            name,
            digest: digest.to_owned(),
        })
        .map_err(|_| refused())?;
    }
    Ok(())
}

pub fn clean(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    format!("/{}", parts.join("/"))
}

// Only compose.yaml is ever mounted writable: a writable folder of the install would let a
// container place a link there that a later bind mount follows out of it on the host.
fn bind(source: &str, writable: bool, dir: &str) -> Result<(), Refused> {
    let path = clean(source);
    let inside = path == dir || path.starts_with(&format!("{dir}/"));
    if inside && (!writable || path == format!("{dir}/compose.yaml")) {
        Ok(())
    } else {
        Err(Refused::Bind(source.to_owned()))
    }
}

fn binds(host: &Value, dir: &str) -> Result<(), Refused> {
    for entry in get(host, "Binds")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let text = entry.as_str().ok_or(Refused::Body)?;
        let mut parts = text.splitn(3, ':');
        let source = parts.next().unwrap_or_default();
        if parts.next().is_none() {
            return Err(Refused::Bind(text.to_owned()));
        }
        if source.starts_with('/') {
            let writable = !parts
                .next()
                .unwrap_or_default()
                .split(',')
                .any(|o| o == "ro");
            bind(source, writable, dir)?;
        }
    }
    for mount in get(host, "Mounts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        match text_of(get(mount, "Type")) {
            "bind" => {
                // A read-only bind that isn't recursive leaves the mounts below it writable.
                let shallow = get(mount, "BindOptions")
                    .and_then(|o| get(o, "ReadOnlyNonRecursive"))
                    .and_then(Value::as_bool)
                    == Some(true);
                let writable =
                    get(mount, "ReadOnly").and_then(Value::as_bool) != Some(true) || shallow;
                bind(text_of(get(mount, "Source")), writable, dir)?;
            }
            "volume" => {
                let options = get(mount, "VolumeOptions");
                let driver = options.and_then(|o| get(o, "DriverConfig"));
                let name = text_of(driver.and_then(|d| get(d, "Name")));
                if !matches!(name, "" | "local")
                    || unset(driver.and_then(|d| get(d, "Options"))).is_some()
                {
                    return Err(Refused::Wider("HostConfig.Mounts volume driver".into()));
                }
                if unset(options.and_then(|o| get(o, "Subpath"))).is_some() {
                    return Err(Refused::Wider("HostConfig.Mounts volume Subpath".into()));
                }
            }
            "image" => {
                let options = get(mount, "ImageOptions");
                if unset(options.and_then(|o| get(o, "Subpath"))).is_some() {
                    return Err(Refused::Wider("HostConfig.Mounts image Subpath".into()));
                }
            }
            "tmpfs" => {}
            other => return Err(Refused::Wider(format!("HostConfig.Mounts type `{other}`"))),
        }
    }
    Ok(())
}

fn keeps_defaults(host: &Value, field: &str, defaults: &[&str]) -> bool {
    match get(host, field) {
        None | Some(Value::Null) => true,
        Some(Value::Array(paths)) => defaults
            .iter()
            .all(|d| paths.iter().any(|p| p.as_str() == Some(*d))),
        Some(_) => false,
    }
}

fn host_config(host: &Value, dir: &str) -> Result<(), Refused> {
    let wider = |field: &str| Err(Refused::Wider(format!("HostConfig.{field}")));
    if let Some(map) = host.as_object() {
        for (key, value) in map {
            let known = HOST_FIELDS.iter().any(|f| f.eq_ignore_ascii_case(key));
            if !known && unset(Some(value)).is_some() {
                return wider(key);
            }
        }
    } else if !host.is_null() {
        return Err(Refused::Body);
    }
    if let Some(field) = NEVER_SET.iter().find(|f| unset(get(host, f)).is_some()) {
        return wider(field);
    }
    let ipc = text_of(get(host, "IpcMode"));
    if !matches!(ipc, "" | "private" | "shareable" | "none") {
        return wider("IpcMode");
    }
    let network = text_of(get(host, "NetworkMode"));
    if network == "host" || network.starts_with("container:") {
        return wider("NetworkMode");
    }
    if !matches!(
        text_of(get(host, "Runtime")),
        "" | "runc" | "io.containerd.runc.v2" | "crun"
    ) {
        return wider("Runtime");
    }
    for cap in get(host, "CapAdd")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let upper = cap.as_str().unwrap_or_default().to_ascii_uppercase();
        let name = upper.strip_prefix("CAP_").unwrap_or(&upper);
        if !DEFAULT_CAPS.contains(&name) {
            return Err(Refused::Wider(format!("HostConfig.CapAdd {name}")));
        }
    }
    for opt in get(host, "SecurityOpt")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let rest = opt
            .as_str()
            .unwrap_or_default()
            .strip_prefix("no-new-privileges");
        if !matches!(rest, Some("" | ":true" | "=true" | ":false" | "=false")) {
            return wider("SecurityOpt");
        }
    }
    if !keeps_defaults(host, "MaskedPaths", MASKED) {
        return wider("MaskedPaths");
    }
    if !keeps_defaults(host, "ReadonlyPaths", READ_ONLY) {
        return wider("ReadonlyPaths");
    }
    binds(host, dir)
}

fn joins_as_runner(spec: &Value, name: Option<&str>) -> bool {
    let named = name.is_some_and(|n| n.eq_ignore_ascii_case(RUNNER_ALIAS));
    let aliased = get(spec, "NetworkingConfig")
        .and_then(|n| get(n, "EndpointsConfig"))
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|endpoints| endpoints.values())
        .filter_map(|e| get(e, "Aliases").and_then(Value::as_array))
        .flatten()
        .any(|a| {
            a.as_str()
                .is_some_and(|a| a.eq_ignore_ascii_case(RUNNER_ALIAS))
        });
    named || aliased
}

// The limit for every container created through the Docker filter, whoever asks: none of
// Kaeso's services needs more, and it keeps a new container from reaching the host.
pub fn create(spec: &mut Value, name: Option<&str>, dir: &str) -> Result<(), Refused> {
    canonical(spec, CONFIG_FIELDS);
    if let Some(host) = spec.get_mut("HostConfig") {
        canonical(host, HOST_FIELDS);
    }
    if let Some(map) = spec.as_object() {
        for (key, value) in map {
            if !CONFIG_FIELDS.contains(&key.as_str()) && unset(Some(value)).is_some() {
                return Err(Refused::Wider(key.clone()));
            }
        }
    }
    by_digest(text_of(spec.get("Image")))?;
    if joins_as_runner(spec, name) {
        self::runner(spec)?;
    }
    host_config(spec.get("HostConfig").unwrap_or(&Value::Null), dir)
}

// A container is started or given files only when the filter could have created it as it is,
// so the filter's limits also hold for containers it never saw created.
pub fn created(container: &Value, dir: &str) -> Result<(), Refused> {
    let mut spec = container.get("Config").cloned().unwrap_or(Value::Null);
    let Some(map) = spec.as_object_mut() else {
        return Err(Refused::Body);
    };
    map.insert(
        "HostConfig".into(),
        container.get("HostConfig").cloned().unwrap_or(Value::Null),
    );
    create(&mut spec, None, dir)
}

// The named volumes a container spec mounts, from `HostConfig.Binds` and `HostConfig.Mounts`.
pub fn named_volumes(spec: &Value) -> Vec<String> {
    let host = get(spec, "HostConfig");
    let binds = host
        .and_then(|h| get(h, "Binds"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter_map(|b| b.split(':').next())
        .filter(|source| !source.is_empty() && !source.starts_with('/'));
    let mounts = host
        .and_then(|h| get(h, "Mounts"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|m| text_of(get(m, "Type")) == "volume")
        .map(|m| text_of(get(m, "Source")))
        .filter(|source| !source.is_empty());
    binds.chain(mounts).map(str::to_owned).collect()
}

const PROJECT_LABEL: &str = "com.docker.compose.project";

pub fn of_project(object: &Value, project: &str) -> bool {
    get(object, "Labels")
        .and_then(|l| l.get(PROJECT_LABEL))
        .and_then(Value::as_str)
        == Some(project)
}

// The volume that holds the filter's own socket would let a container skip docker-proxy, a
// `local` volume with options can be a bind mount of any host path, and a volume of another
// stack on the host holds that stack's data. A volume Docker doesn't know yet is created plain.
pub fn named_volume(
    name: &str,
    own: Option<&str>,
    project: &str,
    inspected: Option<&Value>,
) -> Result<(), Refused> {
    let refused = || Err(Refused::Volume(name.to_owned()));
    if own == Some(name) || name == "docker_filter" || name.ends_with("_docker_filter") {
        return refused();
    }
    match inspected {
        Some(volume)
            if !matches!(text_of(get(volume, "Driver")), "" | "local")
                || unset(get(volume, "Options")).is_some()
                || !of_project(volume, project) =>
        {
            refused()
        }
        _ => Ok(()),
    }
}

// The networks a container spec joins. Docker's default bridge reaches every container on it
// that no network of their own keeps apart, so a container joins named networks only.
pub fn networks(spec: &Value) -> Result<Vec<String>, Refused> {
    let mode = text_of(get(spec, "HostConfig").and_then(|h| get(h, "NetworkMode")));
    let mut joined = match mode {
        "none" => Vec::new(),
        "" | "default" | "bridge" => return Err(Refused::Network(mode.to_owned())),
        named => vec![named.to_owned()],
    };
    for name in get(spec, "NetworkingConfig")
        .and_then(|n| get(n, "EndpointsConfig"))
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|endpoints| endpoints.keys())
    {
        if name != "none" && !joined.contains(name) {
            joined.push(name.clone());
        }
    }
    Ok(joined)
}

// Whose a container is: the install's when Compose made it for the project, or when it is a
// compose runner on a network of the install, which the caller checks.
#[derive(Debug, PartialEq, Eq)]
pub enum Owner {
    Install,
    RunnerOn(String),
    Other,
}

pub fn owner(container: &Value, project: &str) -> Owner {
    let labels = get(container, "Config").and_then(|c| get(c, "Labels"));
    let label = |name: &str| labels.and_then(|l| l.get(name)).and_then(Value::as_str);
    if label(PROJECT_LABEL) == Some(project) {
        return Owner::Install;
    }
    let network = text_of(get(container, "HostConfig").and_then(|h| get(h, "NetworkMode")));
    match label(crate::runner::JOB_LABEL) {
        Some(job) if !job.is_empty() && !network.is_empty() => Owner::RunnerOn(network.to_owned()),
        _ => Owner::Other,
    }
}

// The name Compose gives a container it replaces carries the replaced one's short id first.
fn compose_name(name: &str) -> &str {
    let name = name.trim_start_matches('/');
    match name.split_once('_') {
        Some((id, rest)) if id.len() == 12 && id.bytes().all(|b| b.is_ascii_hexdigit()) => rest,
        _ => name,
    }
}

// Docker resolves a container's name on every network it joins, so on a network other stacks
// may share, a name outside the install's would answer for theirs.
pub fn install_name(name: &str, project: &str) -> bool {
    compose_name(name)
        .strip_prefix(project)
        .and_then(|rest| rest.strip_prefix('-'))
        .is_some_and(|rest| !rest.is_empty())
}

fn same(a: &Value, b: &Value) -> bool {
    match (a.as_object(), b.as_object()) {
        (Some(x), Some(y)) => {
            x.keys()
                .chain(y.keys())
                .all(|k| match (unset(get(a, k)), unset(get(b, k))) {
                    (None, None) => true,
                    (Some(p), Some(q)) => same(p, q),
                    _ => false,
                })
        }
        _ => a == b,
    }
}

// A network the install joins but doesn't own, such as one it shares with a reverse proxy, is
// the admin's choice: a new container joins it only beside the install's containers there, and
// takes no name, alias, address or other setting they don't have there, so it can't answer
// for another stack's names.
pub fn shared(
    network: &str,
    endpoint: Option<&Value>,
    name: Option<&str>,
    project: &str,
    held: &[Value],
) -> Result<(), Refused> {
    if held.is_empty() {
        return Err(Refused::Network(network.to_owned()));
    }
    let refused = || Err(Refused::Shared(network.to_owned()));
    let Some(own) = name.filter(|n| install_name(n, project)).map(compose_name) else {
        return refused();
    };
    let names: Vec<&str> = held
        .iter()
        .flat_map(|h| [get(h, "Aliases"), get(h, "DNSNames")])
        .filter_map(|list| list.and_then(Value::as_array))
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let Some(endpoint) = endpoint.and_then(Value::as_object) else {
        return Ok(());
    };
    for (field, value) in endpoint {
        let Some(value) = unset(Some(value)) else {
            continue;
        };
        let fits = if field.eq_ignore_ascii_case("Aliases") {
            value.as_array().is_some_and(|aliases| {
                aliases.iter().all(|alias| {
                    alias.as_str().is_some_and(|alias| {
                        alias.eq_ignore_ascii_case(own)
                            || names.iter().any(|n| n.eq_ignore_ascii_case(alias))
                    })
                })
            })
        } else {
            held.iter()
                .any(|h| unset(get(h, field)).is_some_and(|v| same(v, value)))
        };
        if !fits {
            return refused();
        }
    }
    Ok(())
}

pub fn pull(query: &str) -> Result<(), Refused> {
    let mut from = None;
    let mut tag = None;
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        let slot = match key.as_ref() {
            "fromImage" => &mut from,
            "tag" => &mut tag,
            "platform" => continue,
            other => return Err(Refused::Call(format!("a pull with `{other}`"))),
        };
        if slot.replace(value.into_owned()).is_some() {
            return Err(Refused::Ambiguous);
        }
    }
    let from = from.unwrap_or_default();
    match tag.as_deref() {
        None | Some("") => by_digest(&from),
        Some(digest) if is_digest(digest) => by_digest(&format!("{}@{digest}", without_tag(&from))),
        Some(other) => Err(Refused::Image(format!("{from}:{other}"))),
    }
}

const NETWORK_FIELDS: &[&str] = &[
    "Name",
    "CheckDuplicate",
    "Driver",
    "Scope",
    "EnableIPv4",
    "EnableIPv6",
    "IPAM",
    "Internal",
    "Attachable",
    "Ingress",
    "ConfigOnly",
    "ConfigFrom",
    "Options",
    "Labels",
];

fn unknown_set(spec: &Value, known: &[&str]) -> Option<String> {
    spec.as_object()?
        .iter()
        .find(|(key, value)| {
            !known.iter().any(|k| k.eq_ignore_ascii_case(key)) && unset(Some(value)).is_some()
        })
        .map(|(key, _)| key.clone())
}

// Docker checks a chosen subnet against no route of the host, so a network over the host's own
// range would take its traffic; the edge network's subnet is the only one an install chooses.
fn ipam(spec: Option<&Value>, subnets: &[String]) -> Result<(), Refused> {
    let wider = |field: &str| Err(Refused::Store(format!("network's IPAM {field}")));
    let Some(ipam) = unset(spec) else {
        return Ok(());
    };
    if let Some(field) = unknown_set(ipam, &["Driver", "Config", "Options"]) {
        return wider(&field);
    }
    if !matches!(text_of(get(ipam, "Driver")), "" | "default") {
        return wider("Driver");
    }
    if unset(get(ipam, "Options")).is_some() {
        return wider("Options");
    }
    for config in get(ipam, "Config")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some(field) = unknown_set(config, &["Subnet"]) {
            return wider(&field);
        }
        let subnet = text_of(get(config, "Subnet"));
        if !subnets.iter().any(|s| s == subnet) {
            return wider(&format!("Subnet `{subnet}`"));
        }
    }
    Ok(())
}

pub fn network(spec: &Value, subnets: &[String]) -> Result<(), Refused> {
    let wider = |field: &str| Err(Refused::Store(format!("network's {field}")));
    if let Some(field) = unknown_set(spec, NETWORK_FIELDS) {
        return wider(&field);
    }
    if !matches!(text_of(get(spec, "Driver")), "" | "bridge") {
        return wider("Driver");
    }
    if !matches!(text_of(get(spec, "Scope")), "" | "local") {
        return wider("Scope");
    }
    if let Some(field) = ["ConfigFrom", "ConfigOnly", "Ingress", "Options"]
        .iter()
        .find(|f| unset(get(spec, f)).is_some())
    {
        return wider(field);
    }
    ipam(get(spec, "IPAM"), subnets)
}

fn is_tag(tag: &str) -> bool {
    tag.len() <= 128
        && tag
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_')
        && tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}

// The updater names a Kaeso image it pulled by digest after its version; any other image under a
// Kaeso name would be what a later `docker compose up` of a tag starts.
pub fn tag(source: &str, query: &str) -> Result<(), Refused> {
    let (name, digest) = source
        .split_once('@')
        .ok_or_else(|| Refused::Image(source.to_owned()))?;
    image(&Image {
        name: name.to_owned(),
        digest: digest.to_owned(),
    })?;
    let mut repo = None;
    let mut to = None;
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        let slot = match key.as_ref() {
            "repo" => &mut repo,
            "tag" => &mut to,
            other => return Err(Refused::Call(format!("a tag with `{other}`"))),
        };
        if slot.replace(value.into_owned()).is_some() {
            return Err(Refused::Ambiguous);
        }
    }
    match (repo.as_deref(), to.as_deref()) {
        (Some(repo), Some(to)) if repo == name && is_tag(to) => Ok(()),
        _ => Err(Refused::Image(format!(
            "{}:{}",
            repo.unwrap_or_default(),
            to.unwrap_or_default()
        ))),
    }
}

pub fn volume(spec: &Value) -> Result<(), Refused> {
    if !matches!(text_of(get(spec, "Driver")), "" | "local") {
        return Err(Refused::Store("volume's Driver".into()));
    }
    match ["DriverOpts", "ClusterVolumeSpec"]
        .iter()
        .find(|f| unset(get(spec, f)).is_some())
    {
        Some(field) => Err(Refused::Store(format!("volume's {field}"))),
        None => Ok(()),
    }
}

pub fn copy_into(container: &Value) -> Result<(), Refused> {
    let state = container.get("State");
    let on = |field: &str| {
        state
            .and_then(|s| s.get(field))
            .and_then(Value::as_bool)
            .unwrap_or(true)
    };
    if on("Running") || on("Restarting") || on("Paused") {
        Err(Refused::Running)
    } else {
        Ok(())
    }
}

pub fn image(image: &Image) -> Result<(), Refused> {
    let known = Service::ALL.iter().any(|s| s.image() == image.name);
    if known && is_digest(&image.digest) {
        Ok(())
    } else {
        Err(Refused::Image(image.reference()))
    }
}

fn reference(spec: &Value) -> Result<(), Refused> {
    let text = spec
        .get("Image")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let parsed = text.split_once('@').map(|(name, digest)| Image {
        name: name.to_owned(),
        digest: digest.to_owned(),
    });
    match parsed {
        Some(i) => image(&i),
        None => Err(Refused::Image(text.to_owned())),
    }
}

fn unset(value: Option<&Value>) -> Option<&Value> {
    match value {
        None | Some(Value::Null) => None,
        Some(Value::Array(a)) if a.is_empty() => None,
        Some(Value::Object(o)) if o.is_empty() => None,
        Some(Value::String(s)) if s.is_empty() => None,
        Some(Value::Bool(false)) => None,
        Some(Value::Number(n)) if n.as_i64() == Some(0) => None,
        Some(v) => Some(v),
    }
}

pub fn container(name: &str, spec: &Value, replaced: &Value) -> Result<(), Refused> {
    reference(spec)?;
    let expected = crate::clone::name(replaced).map_err(|_| Refused::Name {
        expected: String::new(),
        found: name.to_owned(),
    })?;
    if name != expected {
        return Err(Refused::Name {
            expected,
            found: name.to_owned(),
        });
    }
    let old = replaced
        .get("HostConfig")
        .and_then(Value::as_object)
        .ok_or(Refused::NoHostConfig)?;
    let new = spec.get("HostConfig").and_then(Value::as_object);
    for field in CONFINED {
        if unset(new.and_then(|h| h.get(*field))) != unset(old.get(*field)) {
            return Err(Refused::HostConfig(field));
        }
    }
    Ok(())
}

pub fn runner(spec: &Value) -> Result<(), Refused> {
    reference(spec)?;
    let image = spec
        .get("Image")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !image.starts_with(&format!("{}@", Service::Updater.image())) {
        return Err(Refused::Image(image.to_owned()));
    }
    let host = spec.get("HostConfig").and_then(Value::as_object);
    let field = |name: &str| unset(host.and_then(|h| h.get(name)));
    let text = |v: Option<&Value>| v.and_then(Value::as_str).map(str::to_owned);
    let bind = field("Binds")
        .and_then(Value::as_array)
        .filter(|b| b.len() == 1)
        .and_then(|b| text(b.first()))
        .and_then(|b| b.strip_suffix(":ro").map(str::to_owned));
    let same_path = bind
        .as_deref()
        .and_then(|b| b.split_once(':'))
        .is_some_and(|(from, to)| {
            from == to && from.starts_with('/') && from.len() > 1 && !to.contains(':')
        });
    let noexec = |options: &Value| {
        options
            .as_str()
            .is_some_and(|o| o.split(',').any(|o| o == "noexec"))
    };
    let checks: [(&'static str, bool); 11] = [
        ("user", text(spec.get("User")).as_deref() == Some("0:0")),
        ("Entrypoint", unset(spec.get("Entrypoint")).is_none()),
        (
            "Cmd",
            spec.get("Cmd")
                .and_then(Value::as_array)
                .and_then(|c| c.first())
                .and_then(Value::as_str)
                == Some("compose"),
        ),
        ("Binds", same_path),
        (
            "CapDrop",
            field("CapDrop") == Some(&serde_json::json!(["ALL"])),
        ),
        (
            "CapAdd",
            field("CapAdd") == Some(&serde_json::json!(["DAC_OVERRIDE"])),
        ),
        (
            "ReadonlyRootfs",
            field("ReadonlyRootfs") == Some(&Value::Bool(true)),
        ),
        (
            "SecurityOpt",
            field("SecurityOpt") == Some(&serde_json::json!(["no-new-privileges:true"])),
        ),
        (
            "NetworkMode",
            text(field("NetworkMode")).is_some_and(|n| {
                !matches!(n.as_str(), "host" | "bridge" | "default" | "none")
                    && !n.starts_with("container:")
            }),
        ),
        (
            "Memory",
            field("Memory").is_some() && field("PidsLimit").is_some(),
        ),
        (
            "Tmpfs",
            field("Tmpfs")
                .and_then(Value::as_object)
                .is_none_or(|t| t.values().all(noexec))
                && field("Tmpfs").is_none_or(Value::is_object),
        ),
    ];
    if let Some((name, _)) = checks.iter().find(|(_, ok)| !ok) {
        return Err(Refused::Runner(name));
    }
    let widening = [
        "Privileged",
        "Mounts",
        "VolumesFrom",
        "Devices",
        "DeviceRequests",
        "PidMode",
        "IpcMode",
        "UsernsMode",
        "UTSMode",
        "CgroupnsMode",
        "PortBindings",
        "PublishAllPorts",
        "GroupAdd",
        "Sysctls",
        "Runtime",
    ];
    match widening.iter().find(|f| field(f).is_some()) {
        Some(f) => Err(Refused::Runner(f)),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const D: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    fn replaced() -> Value {
        json!({
            "Name": "/kaeso-gateway-1",
            "HostConfig": {
                "Binds": null,
                "CapAdd": null,
                "CapDrop": ["ALL"],
                "NetworkMode": "kaeso_edge",
                "Privileged": false,
                "SecurityOpt": ["no-new-privileges:true"],
                "Mounts": [{ "Type": "bind", "Source": "/srv/kaeso/master-keys", "Target": "/run/secrets/master_keys" }],
                "Memory": 2_147_483_648u64,
                "PidsLimit": 1024,
                "ReadonlyRootfs": true,
                "Tmpfs": { "/tmp": "noexec" },
                "MaskedPaths": ["/proc/kcore", "/proc/keys"],
                "ReadonlyPaths": ["/proc/sys", "/proc/sysrq-trigger"],
                "LogConfig": { "Type": "json-file", "Config": { "max-size": "10m" } }
            }
        })
    }

    fn spec(host: Value) -> Value {
        json!({ "Image": format!("ghcr.io/logicplanes/kaeso-gateway@{D}"), "HostConfig": host })
    }

    #[test]
    fn a_clone_of_the_replaced_container_passes() {
        let host = replaced()["HostConfig"].clone();
        assert_eq!(
            container("kaeso-gateway-1", &spec(host), &replaced()),
            Ok(())
        );
    }

    #[test]
    fn empty_and_missing_settings_are_the_same() {
        let mut host = replaced()["HostConfig"].clone();
        host["Binds"] = json!([]);
        host["Privileged"] = Value::Null;
        host.as_object_mut().unwrap().remove("CapAdd");
        host["Init"] = json!(false);
        host["OomKillDisable"] = json!(false);
        host["ShmSize"] = json!(0);
        host["CpuShares"] = json!(512);
        assert_eq!(
            container("kaeso-gateway-1", &spec(host), &replaced()),
            Ok(())
        );
    }

    #[test]
    fn any_setting_that_widens_the_container_is_refused() {
        let wider = [
            ("Privileged", json!(true)),
            ("CapAdd", json!(["SYS_ADMIN"])),
            ("CapDrop", json!([])),
            ("Devices", json!([{ "PathOnHost": "/dev/sda" }])),
            ("PidMode", json!("host")),
            ("NetworkMode", json!("host")),
            ("Binds", json!(["/:/host"])),
            (
                "Mounts",
                json!([{ "Type": "bind", "Source": "/", "Target": "/host" }]),
            ),
            ("SecurityOpt", json!(["seccomp=unconfined"])),
            ("UsernsMode", json!("host")),
            ("ReadonlyRootfs", json!(false)),
            ("Tmpfs", json!({ "/run": "exec,suid" })),
            ("MaskedPaths", json!([])),
            ("ReadonlyPaths", json!([])),
            ("VolumeDriver", json!("example")),
            (
                "PortBindings",
                json!({ "8080/tcp": [{ "HostIp": "0.0.0.0", "HostPort": "8080" }] }),
            ),
            ("PublishAllPorts", json!(true)),
            ("ExtraHosts", json!(["api.openai.com:203.0.113.7"])),
            ("Dns", json!(["203.0.113.7"])),
            ("DnsOptions", json!(["ndots:15"])),
            ("DnsSearch", json!(["example.com"])),
            ("Links", json!(["/kaeso-postgres-1:/kaeso-gateway-1/db"])),
            ("GroupAdd", json!(["0"])),
            ("CgroupParent", json!("/")),
            (
                "Ulimits",
                json!([{ "Name": "nofile", "Soft": 1_048_576, "Hard": 1_048_576 }]),
            ),
            ("Memory", json!(0)),
            ("MemorySwap", json!(-1)),
            ("ShmSize", json!(17_179_869_184u64)),
            ("OomKillDisable", json!(true)),
            ("PidsLimit", json!(-1)),
            ("Init", json!(true)),
            (
                "LogConfig",
                json!({ "Type": "gelf", "Config": { "gelf-address": "udp://203.0.113.7:12201" } }),
            ),
        ];
        for (field, value) in wider {
            let mut host = replaced()["HostConfig"].clone();
            host[field] = value;
            assert_eq!(
                container("kaeso-gateway-1", &spec(host), &replaced()),
                Err(Refused::HostConfig(
                    CONFINED.iter().find(|f| **f == field).unwrap()
                )),
                "{field}"
            );
        }
    }

    #[test]
    fn only_kaeso_images_by_digest_and_the_same_name_pass() {
        let host = replaced()["HostConfig"].clone();
        for image in [
            "ghcr.io/logicplanes/kaeso-gateway:0.1.0".to_owned(),
            format!("docker.io/library/alpine@{D}"),
            format!("ghcr.io/logicplanes/kaeso-gateway@{}", D.to_uppercase()),
            String::new(),
        ] {
            let mut s = spec(host.clone());
            s["Image"] = json!(image);
            assert!(
                matches!(
                    container("kaeso-gateway-1", &s, &replaced()),
                    Err(Refused::Image(_))
                ),
                "{image}"
            );
        }
        assert!(matches!(
            container("kaeso-postgres-1", &spec(host.clone()), &replaced()),
            Err(Refused::Name { .. })
        ));
        assert_eq!(
            container(
                "kaeso-gateway-1",
                &spec(host),
                &json!({ "Name": "/kaeso-gateway-1" })
            ),
            Err(Refused::NoHostConfig)
        );
    }

    fn runner_spec() -> Value {
        json!({
            "Image": format!("ghcr.io/logicplanes/kaeso-updater@{D}"),
            "User": "0:0",
            "Cmd": ["compose", "up", "600"],
            "HostConfig": {
                "Binds": ["/srv/kaeso:/srv/kaeso:ro"],
                "CapDrop": ["ALL"],
                "CapAdd": ["DAC_OVERRIDE"],
                "SecurityOpt": ["no-new-privileges:true"],
                "ReadonlyRootfs": true,
                "NetworkMode": "kaeso_docker",
                "Memory": 268_435_456,
                "PidsLimit": 128,
                "Privileged": false
            }
        })
    }

    #[test]
    fn the_compose_runner_gets_exactly_its_narrow_settings() {
        assert_eq!(runner(&runner_spec()), Ok(()));
        let wider: [(&str, Value, &str); 17] = [
            ("/User", json!("65532:65532"), "user"),
            ("/Entrypoint", json!(["/bin/sh"]), "Entrypoint"),
            ("/Cmd", json!(["/srv/kaeso/compose.yaml"]), "Cmd"),
            ("/HostConfig/CapAdd", json!(["DAC_READ_SEARCH"]), "CapAdd"),
            ("/HostConfig/Binds", json!(["/:/:ro"]), "Binds"),
            (
                "/HostConfig/Binds",
                json!(["/srv/kaeso:/srv/kaeso"]),
                "Binds",
            ),
            (
                "/HostConfig/Binds",
                json!(["/srv/kaeso:/kaeso:ro"]),
                "Binds",
            ),
            (
                "/HostConfig/Binds",
                json!(["/srv/kaeso:/srv/kaeso:ro", "/etc:/etc:ro"]),
                "Binds",
            ),
            (
                "/HostConfig/CapAdd",
                json!(["DAC_OVERRIDE", "SYS_ADMIN"]),
                "CapAdd",
            ),
            ("/HostConfig/CapDrop", json!([]), "CapDrop"),
            ("/HostConfig/ReadonlyRootfs", json!(false), "ReadonlyRootfs"),
            ("/HostConfig/SecurityOpt", json!([]), "SecurityOpt"),
            ("/HostConfig/NetworkMode", json!("host"), "NetworkMode"),
            ("/HostConfig/PidsLimit", json!(0), "Memory"),
            ("/HostConfig/Privileged", json!(true), "Privileged"),
            ("/HostConfig/PidMode", json!("host"), "PidMode"),
            (
                "/HostConfig/Mounts",
                json!([{ "Type": "bind", "Source": "/", "Target": "/host" }]),
                "Mounts",
            ),
        ];
        for (pointer, value, field) in wider {
            let mut spec = runner_spec();
            let mut target = &mut spec;
            for key in pointer.trim_start_matches('/').split('/') {
                target = &mut target[key];
            }
            *target = value;
            assert_eq!(runner(&spec), Err(Refused::Runner(field)), "{pointer}");
        }
        let mut gateway = runner_spec();
        gateway["Image"] = json!(format!("ghcr.io/logicplanes/kaeso-gateway@{D}"));
        assert!(matches!(runner(&gateway), Err(Refused::Image(_))));
    }

    #[test]
    fn a_name_of_the_install_s_is_one_compose_gives_its_containers() {
        for name in [
            "kaeso-gateway-1",
            "/kaeso-gateway-1",
            "0123456789ab_kaeso-console-1",
            "kaeso-gateway-1-previous",
        ] {
            assert!(install_name(name, "kaeso"), "{name}");
        }
        for name in [
            "kaeso",
            "kaeso-",
            "kaesox-gateway-1",
            "nextcloud",
            "0123456789ab_nextcloud",
            "0123456789xy_kaeso-console-1x",
            "gateway",
        ] {
            assert!(!install_name(name, "kaeso"), "{name}");
        }
    }

    #[test]
    fn a_container_is_the_install_s_by_its_project_or_as_a_runner() {
        let labelled = |labels: Value, network: &str| json!({ "Config": { "Labels": labels }, "HostConfig": { "NetworkMode": network } });
        let project = json!({ "com.docker.compose.project": "kaeso" });
        let runner = json!({ crate::runner::JOB_LABEL: "upd_1" });
        assert_eq!(
            owner(&labelled(project, "kaeso_edge"), "kaeso"),
            Owner::Install
        );
        assert_eq!(
            owner(&labelled(runner.clone(), "kaeso_docker"), "kaeso"),
            Owner::RunnerOn("kaeso_docker".into())
        );
        assert_eq!(owner(&labelled(runner, ""), "kaeso"), Owner::Other);
        let other = json!({ "com.docker.compose.project": "kaeso-demo" });
        assert_eq!(owner(&labelled(other, "kaeso_edge"), "kaeso"), Owner::Other);
        assert_eq!(owner(&json!({}), "kaeso"), Owner::Other);
    }

    #[test]
    fn a_pull_must_name_its_image_by_digest() {
        let d = D;
        for fine in [
            format!("fromImage=docker.io%2Flibrary%2Fpostgres&tag={d}"),
            format!("fromImage=postgres%3A18.6-alpine&tag={d}&platform=linux%2Farm64"),
            format!("fromImage=registry.example.com%3A5000%2Fown%2Fapp%40{d}"),
            format!("fromImage=ghcr.io%2Flogicplanes%2Fkaeso-updater&tag={d}"),
        ] {
            assert_eq!(pull(&fine), Ok(()), "{fine}");
        }
        for refused in [
            "fromImage=postgres&tag=18.6-alpine".to_owned(),
            "fromImage=postgres".to_owned(),
            format!("fromImage=%40{d}"),
            format!("fromImage=ghcr.io%2Flogicplanes%2Fkaeso-miner&tag={d}"),
            format!("fromImage=x%40{d}&tag={d}"),
            format!("fromSrc=-&tag={d}"),
            format!("fromImage=a&tag={d}&tag={d}"),
        ] {
            assert!(pull(&refused).is_err(), "{refused}");
        }
    }

    #[test]
    fn bind_mounts_stay_in_the_install_and_only_compose_yaml_is_writable() {
        assert_eq!(clean("/srv//kaeso/./a/../b/"), "/srv/kaeso/b");
        assert_eq!(clean("/.."), "/");
        let dir = "/srv/kaeso";
        assert_eq!(bind("/srv/kaeso", false, dir), Ok(()));
        assert_eq!(bind("/srv/kaeso/master-keys", false, dir), Ok(()));
        assert_eq!(bind("/srv/kaeso/./compose.yaml", true, dir), Ok(()));
        for (source, writable) in [
            ("/srv/kaeso", true),
            ("/srv/kaeso/data", true),
            ("/srv/kaeso-2", false),
            ("/srv/kaeso/../etc", false),
            ("/", false),
        ] {
            assert!(bind(source, writable, dir).is_err(), "{source}");
        }
    }

    #[test]
    fn files_are_copied_only_into_a_container_that_does_not_run() {
        let state = |running: bool, restarting: bool, paused: bool| json!({ "State": { "Running": running, "Restarting": restarting, "Paused": paused } });
        assert_eq!(copy_into(&state(false, false, false)), Ok(()));
        for running in [
            state(true, false, false),
            state(false, true, false),
            state(false, false, true),
            json!({}),
        ] {
            assert_eq!(copy_into(&running), Err(Refused::Running));
        }
    }

    #[test]
    fn only_kaeso_images_are_pulled_and_only_by_digest() {
        let ok = Image {
            name: Service::Console.image().into(),
            digest: D.into(),
        };
        assert_eq!(image(&ok), Ok(()));
        let tag = Image {
            name: Service::Console.image().into(),
            digest: "latest".into(),
        };
        assert!(image(&tag).is_err());
        let other = Image {
            name: "ghcr.io/example/miner".into(),
            digest: D.into(),
        };
        assert!(image(&other).is_err());
    }
}
