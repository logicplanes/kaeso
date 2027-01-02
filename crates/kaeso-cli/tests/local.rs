#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::fs::File;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::sync::Mutex;

use axum::Router;
use axum::http::StatusCode;
use axum::routing::get;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::process::Command;

// A `docker` that answers as Docker and Compose do, keeps what runs in files and writes down
// every call, so the tests see what kaeso asks of Docker without a Docker engine.
const DOCKER: &str = r#"#!/bin/sh
state="$FAKE_DOCKER"
printf '%s\n' "$*" >>"$state/calls"
project() { sed -n 's/^COMPOSE_PROJECT_NAME=//p' .env; }
address() { sed -n 's/^KAESO_PUBLIC_URL=//p' .env; }
release() { sed -n 's/.*kaeso-gateway:\([0-9.]*\).*/\1/p' compose.yaml | head -n 1; }
listing() {
  for running in "$state"/running-*; do
    [ -f "$running" ] || continue
    name="${running##*/running-}"
    case "$1" in *"=$name" | label=com.docker.compose.project) ;; *) continue ;; esac
    version="$(cat "$running")"
    if [ -f "$state/no-gateway" ]; then
      :
    elif [ -f "$state/by-updater" ]; then
      printf '%s\tgateway\t%s\te6675a2bf4be\tgateway1\tkaeso-local-gateway-1\t\t%s\n' "$name" "$(cat "$state/by-updater")" "$version"
    elif [ -f "$state/unhealthy" ]; then
      printf '%s\tgateway\trunning\tUp 2 minutes (unhealthy)\tghcr.io/logicplanes/kaeso-gateway:%s@sha256:abc\n' "$name" "$version"
    else
      printf '%s\tgateway\trunning\tUp 2 minutes (healthy)\tghcr.io/logicplanes/kaeso-gateway:%s@sha256:abc\n' "$name" "$version"
    fi
    [ -f "$state/no-caddy" ] || printf '%s\tcaddy\trunning\tUp 2 minutes (healthy)\tghcr.io/logicplanes/kaeso-console:%s\n' "$name" "$version"
    printf '%s\tpostgres\trunning\tUp 2 minutes (healthy)\tpostgres:18\n' "$name"
    printf '%s\tcaddy-init\texited\tExited (0) 2 minutes ago\tghcr.io/logicplanes/kaeso-console:%s\n' "$name" "$version"
    [ ! -f "$state/updater" ] || printf '%s\tupdater\t%s\tUp 2 minutes (healthy)\tghcr.io/logicplanes/kaeso-updater:%s\tupdater1\n' "$name" "$(cat "$state/updater")" "$version"
    [ ! -f "$state/more" ] || sed "s/^/$name\t/" "$state/more"
  done
}
# The last migration that ran, which a gateway of an earlier release refuses.
migrated() { cat "$state/migrated" 2>/dev/null || echo 20260101000000; }
# What a test has happen at a call, such as the updater going on while kaeso waits.
at() { [ ! -f "$state/at-$1" ] || . "$state/at-$1"; }
[ "$1" != ps ] || at ps
case "$*" in
  "info "*)
    at info
    case "$APPDIR$LD_LIBRARY_PATH$PATH" in *.mount_*) touch "$state/of-the-app" ;; esac
    if [ -f "$state/stopped" ]; then
      echo '{"ServerErrors":["Cannot connect to the Docker daemon at unix:///var/run/docker.sock. Is the docker daemon running?"]}'
      exit 1
    fi
    echo '{"ServerVersion":"'"$(cat "$state/engine-version" 2>/dev/null || echo 29.1.0)"'","OperatingSystem":"Ubuntu 24.04","DockerRootDir":"/nowhere/docker","Architecture":"x86_64","MemTotal":'"$(cat "$state/memory" 2>/dev/null || echo 8000000000)"',"SecurityOptions":["name=seccomp"'"$([ ! -f "$state/rootless" ] || echo ',"name=rootless"')"'],"ID":"'"$(cat "$state/id" 2>/dev/null || echo engine-1)"'"}' ;;
  "version --format "*)
    at version
    if [ -f "$state/stopped" ]; then echo 'Cannot connect to the Docker daemon at unix:///var/run/docker.sock. Is the docker daemon running?' >&2; exit 1; fi
    echo '{"Client":{},"Server":{"Platform":{"Name":"Docker Engine - Community"},"Version":"29.1.0","Arch":"amd64","Components":[{"Name":"Engine"}'"$([ ! -f "$state/rootless" ] || echo ',{"Name":"rootlesskit"}')"']}}' ;;
  "context inspect --format "*) cat "$state/context" 2>/dev/null || printf 'default\tunix:///var/run/docker.sock\n' ;;
  "buildx imagetools inspect --raw "*)
    at manifest
    cat "$state/manifest-$(echo "$5" | sed -e 's#.*/##' -e 's#[@:].*##')" 2>/dev/null || { echo 'no such manifest' >&2; exit 1; } ;;
  "inspect --format "*com.docker.compose.service*" tunnel1") echo tunnel ;;
  "compose version --short") cat "$state/compose-version" 2>/dev/null || echo 2.40.0 ;;
  "network ls -q") [ ! -f "$state/networks" ] || echo abc ;;
  "network inspect "*) cat "$state/networks" ;;
  "volume ls "*) [ ! -f "$state/volumes" ] || cat "$state/volumes" ;;
  "ps --all --filter label=app.kaeso.updater.runner="*)
    [ ! -f "$state/ps-fails" ] || { cat "$state/ps-fails" >&2; exit 1; }
    [ ! -f "$state/runner" ] || echo "runner1 $(cat "$state/runner")" ;;
  "ps "*) if [ -f "$state/listing" ]; then cat "$state/listing"; else listing "$4"; fi ;;
  "run --rm --log-driver none "*" --entrypoint getent "*" ahostsv4 host.docker.internal" | "run --rm --log-driver none --entrypoint getent "*" ahostsv4 host.docker.internal")
    at lookup
    address="$(cat "$state/computer" 2>/dev/null)" || exit 2
    printf '%s  STREAM host.docker.internal\n%s  DGRAM\n%s  RAW\n' "$address" "$address" "$address" ;;
  "run --rm --log-driver none --entrypoint wget "*)
    for url; do :; done
    [ -f "$state/leads-here" ] || { echo "wget: can't connect to remote host: Connection refused" >&2; exit 1; }
    exec curl -s -m 5 --noproxy '*' "http://127.0.0.1:${url##*:}" ;;
  "run --rm --log-driver none "*) echo "1:c29tZSBrZXkgbWF0ZXJpYWw" ;;
  "run --rm --user 0:0 "*) at own ;;
  "compose config --images")
    echo "ghcr.io/logicplanes/kaeso-gateway:$(release)@sha256:abc"
    echo "ghcr.io/logicplanes/kaeso-console:$(release)@sha256:def" ;;
  "compose config --format json")
    console='"image":"ghcr.io/logicplanes/kaeso-console:1.4.0"'
    services='"caddy":{'$console',"restart":"unless-stopped"},"caddy-init":{'$console',"restart":"no"},"gateway":{"image":"ghcr.io/logicplanes/kaeso-gateway:1.4.0","restart":"unless-stopped"},"postgres":{"image":"postgres:18@sha256:abc","restart":"unless-stopped"}'
    [ ! -f "$state/updates-itself" ] || services="$services"',"updater":{"restart":"unless-stopped"}'
    [ ! -s "$state/more" ] || services="$services"',"docker-filter":{"restart":"unless-stopped"},"docker-proxy":{"restart":"unless-stopped"}'
    echo "{\"services\":{$services}}" ;;
  "compose config --services")
    printf 'gateway\ncaddy\ncaddy-init\npostgres\n'
    [ ! -f "$state/tunnel" ] || echo tunnel
    [ ! -f "$state/clickhouse" ] || echo clickhouse
    [ ! -f "$state/updates-itself" ] || printf 'updater\nupdater-init\ndocker-proxy\ndocker-filter\n' ;;
  "cp updater1:/state/job.json -")
    at cp
    [ ! -f "$state/cp-fails" ] || { cat "$state/cp-fails" >&2; exit 1; }
    [ -f "$state/job.json" ] || { echo 'Error response from daemon: Could not find the file /state/job.json in container updater1' >&2; exit 1; }
    printf 'job.json\0\0\0000100644\0ustar\0'
    cat "$state/job.json"
    printf '\0\0\0' ;;
  "cp updater1:/maintenance/active -") [ -f "$state/flag" ] ;;
  "stop updater1") echo exited >"$state/updater"; at stop ;;
  "start updater1") echo running >"$state/updater"; at start ;;
  "compose up --detach --no-recreate --wait --wait-timeout 300 "*)
    [ ! -f "$state/no-database" ] || { echo "container kaeso-local-postgres-1 is unhealthy" >&2; exit 1; } ;;
  "compose exec -T postgres psql -U postgres -d kaeso -tAc SELECT max(version) FROM _sqlx_migrations") migrated ;;
  "compose exec -T clickhouse sh -c "*"SELECT max(version) FROM kaeso_migrations"*) cat "$state/clickhouse" ;;
  "compose up --detach --no-recreate updater")
    [ ! -f "$state/updater-broken" ] || exit 1
    echo running >"$state/updater"; at start ;;
  "rm runner1") [ -f "$state/rm-fails" ] || rm -f "$state/runner" ;;
  "stop runner1") rm -f "$state/runner" ;;
  "stop more"*) sed -e "/$2/s/running/exited/" -e "/$2/s/ (unhealthy)//" "$state/more" >"$state/more.new"; mv "$state/more.new" "$state/more" ;;
  "rename more"*) sed "/$2/s/[0-9a-f]*_$3/$3/" "$state/more" >"$state/more.new"; mv "$state/more.new" "$state/more" ;;
  "rm more"*)
    [ ! -s "$state/rm-fails" ] || { cat "$state/rm-fails" >&2; exit 1; }
    sed "/$2/d" "$state/more" >"$state/more.new"; mv "$state/more.new" "$state/more" ;;
  "compose run --rm --no-deps -T --user 65532:65532 updater-init sh -c "*)
    [ ! -f "$state/run-fails" ] || { cat "$state/run-fails" >&2; exit 1; }
    for script in "$@"; do :; done
    mkdir -p "$state/active"
    script="$(printf '%s' "$script" | sed -e "s#/state#$state#" -e "s#/maintenance/active#$state/flag#" -e "s#/kaeso/compose.yaml#$PWD/compose.yaml#")"
    sh -c "$script" ;;
  "compose pull"*)
    at pull
    if [ -f "$state/pull-fails" ]; then cat "$state/pull-fails" >&2; exit 1; fi ;;
  "compose run "*)
    at settings
    if [ -f "$state/refuses" ]; then echo "Error: configuration: smtp.port is not a port" >&2; exit 1; fi ;;
  "compose up "*)
    if [ -f "$state/up-fails" ]; then cat "$state/up-fails" >&2; rm -f "$state/up-fails"; exit 1; fi
    at up "$@"
    # Compose counts a container an update left behind as the service, and gives up on one that
    # is unhealthy already.
    if left="$(grep -oE '[0-9a-f]{12}_[a-z0-9-]+' "$state/more" 2>/dev/null)"; then
      echo "dependency failed to start: container $left has no healthcheck configured" >&2
      exit 1
    fi
    case "$*" in *updater*)
      if grep 'docker-proxy' "$state/more" 2>/dev/null | grep -q unhealthy; then
        echo "dependency failed to start: container kaeso-local-docker-proxy-1 is unhealthy" >&2
        exit 1
      fi ;;
    esac
    if [ "$(release)" = 1.3.0 ] && [ "$(migrated)" -gt 20260101000000 ]; then
      echo 1.3.0 >"$state/running-$(project)"
      rm -f "$state/by-updater" "$state/no-gateway"
      touch "$state/unhealthy"
      echo "dependency failed to start: container kaeso-local-gateway-1 is unhealthy" >&2
      exit 1
    fi
    rm -f "$state/no-caddy" "$state/no-gateway" "$state/by-updater"
    case "$*" in *" 900 updater" | *" 900") [ ! -f "$state/updates-itself" ] || echo running >"$state/updater" ;; esac
    release >"$state/running-$(project)" ;;
  "compose down" | "compose --profile * down --volumes --remove-orphans")
    at down
    if [ -f "$state/down-fails" ]; then cat "$state/down-fails" >&2; exit 1; fi
    rm -f "$state/running-$(project)" "$state/updater" ;;
  "compose restart"*) ;;
  "compose rm --stop --force gateway caddy caddy-init") ;;
  "compose port caddy 80") if [ -f "$state/port" ]; then cat "$state/port"; else address | sed 's#.*:#127.0.0.1:#'; fi ;;
  "compose logs --no-log-prefix --tail 15 gateway")
    [ "$(migrated)" = 20260101000000 ] || echo "Error: PostgreSQL migrations: the database was migrated by a newer version of Kaeso (migration $(migrated) is unknown to this version); run that version or newer" ;;
  "compose logs "*)
    at logs
    echo 'gateway-1  | {"level":"INFO","message":"listening"}'
    echo 'caddy-1    | serving'
    [ ! -f "$state/interrupted" ] || exit "$(cat "$state/interrupted")" ;;
  "compose exec -T gateway kaeso-instance --version")
    [ -f "$state/running-$(project)" ] || { echo 'service "gateway" is not running' >&2; exit 1; } ;;
  "compose exec -T gateway kaeso-instance setup-link")
    [ ! -f "$state/no-link" ] || { echo 'the database is not answering' >&2; exit 1; }
    if [ ! -f "$state/set-up" ]; then printf '%s/setup#token=first-start\n\nThe link works once.\n' "$(address)"; fi ;;
  "compose exec -T gateway kaeso-instance user reset-2fa nobody@example.com")
    echo "No account matches." >&2
    exit 3 ;;
  "compose exec -T gateway kaeso-instance "*)
    shift 5
    echo "kaeso-instance ran: $*" ;;
  *)
    echo "unexpected: $*" >&2
    exit 64 ;;
esac
"#;

const COMPOSE: &str = "name: kaeso\nservices:\n  gateway:\n    image: ghcr.io/logicplanes/kaeso-gateway:VERSION@sha256:abc\n";

fn compose(version: &str) -> String {
    COMPOSE.replace("VERSION", version)
}

fn manifest(version: &str, manual: bool) -> String {
    let hash: String = Sha256::digest(compose(version).as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let digest = format!("sha256:{}", "a".repeat(64));
    let migration = match version {
        "1.3.0" | "1.3.1" | "1.3.5" => "20260101000000_first",
        _ => "20260201000000_second",
    };
    json!({
        "schema": 1, "version": version, "commit": "f".repeat(40), "manual": manual,
        "manual_since": manual.then_some(version), "updater_protocol": 2,
        "images": {
            "gateway": { "name": "ghcr.io/logicplanes/kaeso-gateway", "digest": digest },
            "console": { "name": "ghcr.io/logicplanes/kaeso-console", "digest": digest },
            "updater": { "name": "ghcr.io/logicplanes/kaeso-updater", "digest": digest },
        },
        "compose": { "name": "compose.yaml", "sha256": hash },
        "migrations": { "postgres": migration, "clickhouse": if matches!(version, "1.3.0" | "1.3.1") { "0001_first" } else { "0002_second" } },
    })
    .to_string()
}

// Releases as GitHub serves them: 1.4.0 is the latest, 1.3.0 an earlier one, 2.0.0 asks for
// steps by hand, and 1.3.9's compose.yaml is not the one its manifest names.
async fn releases() -> String {
    let mut app = Router::new();
    for (path, version, manual) in [
        ("/latest/download", "1.4.0", false),
        ("/download/v1.4.0", "1.4.0", false),
        ("/download/v1.3.0", "1.3.0", false),
        ("/download/v1.3.5", "1.3.5", false),
        ("/download/v1.3.1", "1.3.1", false),
        ("/download/v2.0.0", "2.0.0", true),
    ] {
        let (release, file) = (manifest(version, manual), compose(version));
        app = app
            .route(
                &format!("{path}/release.json"),
                get(move || async move { release }),
            )
            .route(
                &format!("{path}/compose.yaml"),
                get(move || async move { file }),
            );
    }
    let tampered = manifest("1.3.9", false);
    app = app
        .route(
            "/download/v1.3.9/release.json",
            get(move || async move { tampered }),
        )
        .route(
            "/download/v1.3.9/compose.yaml",
            get(|| async { "services: {}\n" }),
        )
        .fallback(|| async { StatusCode::NOT_FOUND });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{address}")
}

// Kaeso behind Caddy: each install's port answers while its services run, and says 503 while the
// flag of an update is up.
async fn serve(config: PathBuf, fake: PathBuf) {
    let mut open: std::collections::HashMap<PathBuf, tokio::task::JoinHandle<()>> =
        std::collections::HashMap::new();
    loop {
        for dir in std::fs::read_dir(config.join("local"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let dir = dir.path();
            let name = dir.file_name().unwrap().to_string_lossy().into_owned();
            let runs = fake.join(format!("running-kaeso-{name}")).exists()
                && !["no-gateway", "no-caddy"]
                    .iter()
                    .any(|gone| fake.join(gone).exists());
            if !runs {
                if let Some(server) = open.remove(&dir) {
                    server.abort();
                }
                continue;
            }
            if open.contains_key(&dir) {
                continue;
            }
            let Ok(env) = std::fs::read_to_string(dir.join(".env")) else {
                continue;
            };
            let port = setting(&env, "KAESO_PUBLIC_URL")
                .rsplit(':')
                .next()
                .unwrap()
                .to_owned();
            let Ok(listener) = tokio::net::TcpListener::bind(format!("127.0.0.1:{port}")).await
            else {
                continue;
            };
            let flag = fake.join("flag");
            let app = Router::new().route(
                "/platform/v1/auth/methods",
                get(move || async move {
                    if flag.exists() {
                        StatusCode::SERVICE_UNAVAILABLE
                    } else {
                        StatusCode::OK
                    }
                }),
            );
            open.insert(
                dir,
                tokio::spawn(async move { axum::serve(listener, app).await.unwrap() }),
            );
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
}

// One more program on the PATH, which writes down how it was called.
fn program(folder: &Path, name: &str, script: &str) {
    let path = folder.join(name);
    let script = format!(
        "#!/bin/sh\nstate=\"$FAKE_DOCKER\"\necho \"{name} $*\" >>\"$state/programs\"\n{script}"
    );
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

struct Machine {
    config: PathBuf,
    fake: PathBuf,
    releases: String,
}

struct Ran {
    code: i32,
    out: String,
    err: String,
}

impl Ran {
    fn of(output: Output) -> Ran {
        Ran {
            code: output.status.code().unwrap(),
            out: String::from_utf8(output.stdout).unwrap(),
            err: String::from_utf8(output.stderr).unwrap(),
        }
    }

    fn json(&self) -> Value {
        serde_json::from_str(&self.out).unwrap_or_else(|_| panic!("not JSON: {}", self.out))
    }

    fn error(&self) -> Value {
        let start = if self.err.starts_with("{\n") {
            0
        } else {
            self.err.find("\n{\n").map_or(0, |at| at + 1)
        };
        serde_json::from_str::<Value>(&self.err[start..])
            .unwrap_or_else(|_| panic!("not JSON: {}", self.err))["error"]
            .clone()
    }
}

impl Machine {
    async fn new(name: &str) -> Machine {
        let root =
            std::env::temp_dir().join(format!("kaeso-local-{name}-{}", uuid::Uuid::now_v7()));
        let (config, fake) = (root.join("config"), root.join("docker"));
        std::fs::create_dir_all(&config).unwrap();
        std::fs::create_dir_all(&fake).unwrap();
        let docker = fake.join("docker");
        std::fs::write(&docker, DOCKER).unwrap();
        std::fs::set_permissions(&docker, std::fs::Permissions::from_mode(0o755)).unwrap();
        // The machine's own Docker is never started.
        for name in ["systemctl", "open"] {
            program(&fake, name, "exit 1\n");
        }
        tokio::spawn(serve(config.clone(), fake.clone()));
        Machine {
            config,
            fake,
            releases: releases().await,
        }
    }

    // Without --port, `kaeso up` looks for a free one from 8080 on, and looking binds it for a
    // moment. Two tests that do so at once can each take the port for taken, so a new install gets a
    // port of its own here.
    fn own_port(&self, args: &[&str]) -> Vec<String> {
        let ["up", rest @ ..] = args else {
            return Vec::new();
        };
        let name = rest
            .first()
            .filter(|name| !name.starts_with('-'))
            .unwrap_or(&"local");
        if rest.contains(&"--port") || self.install(name).join(".env").exists() {
            return Vec::new();
        }
        vec!["--port".to_owned(), free_port().to_string()]
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kaeso"));
        command
            .args(args)
            .args(self.own_port(args))
            .env_clear()
            .env("KAESO_CONFIG_DIR", &self.config)
            .env("KAESO_CREDENTIAL_STORE", "file")
            .env("KAESO_LANG", "en")
            .env("KAESO_RELEASES_URL", &self.releases)
            .env("FAKE_DOCKER", &self.fake)
            .env("PATH", format!("{}:/usr/bin:/bin", self.fake.display()))
            .env("KAESO_DOCKER_FOLDERS", "")
            .env("KAESO_DOCKER_CHECK_MS", "20000")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // `cargo llvm-cov` counts the lines the command ran only when it knows where to write them.
        if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
            command.env("LLVM_PROFILE_FILE", profile);
        }
        command
    }

    async fn run(&self, args: &[&str]) -> Ran {
        Ran::of(self.command(args).output().await.unwrap())
    }

    fn set(&self, name: &str, content: &str) {
        std::fs::write(self.fake.join(name), content).unwrap();
    }

    fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(self.fake.join("calls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn programs(&self) -> Vec<String> {
        std::fs::read_to_string(self.fake.join("programs"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn forget_calls(&self) {
        let _ = std::fs::remove_file(self.fake.join("calls"));
    }

    fn install(&self, name: &str) -> PathBuf {
        self.config.join("local").join(name)
    }

    fn file(&self, name: &str, file: &str) -> String {
        std::fs::read_to_string(self.install(name).join(file)).unwrap()
    }

    fn list(&self) -> Value {
        serde_json::from_str(&std::fs::read_to_string(self.config.join("instances.json")).unwrap())
            .unwrap()
    }
}

// A port no other test has, in this run or another one on this machine: a lock on a file named after
// it holds it until this process ends. Below the ports the system hands out by itself (from 32768 on
// Linux, from 49152 on macOS), so no socket of a test beside this one takes it either. It is asked
// and never bound: a program another test starts at that moment would inherit it.
fn free_port() -> u16 {
    static HELD: Mutex<Vec<File>> = Mutex::new(Vec::new());
    let locks = std::env::temp_dir().join("kaeso-test-ports");
    std::fs::create_dir_all(&locks).unwrap();
    (20_000..32_000)
        .find(|port| {
            let Ok(lock) = File::create(locks.join(port.to_string())) else {
                return false;
            };
            let free = lock.try_lock().is_ok()
                && std::net::TcpStream::connect(("127.0.0.1", *port)).is_err();
            if free {
                HELD.lock().unwrap().push(lock);
            }
            free
        })
        .unwrap()
}

fn setting<'a>(env: &'a str, key: &str) -> &'a str {
    env.lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
        .unwrap_or_else(|| panic!("no {key} in {env}"))
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[tokio::test]
async fn up_installs_starts_and_lists_a_kaeso_and_says_how_to_create_the_first_user() {
    let machine = Machine::new("up").await;
    let port = free_port().to_string();
    let ran = machine.run(&["up", "--port", &port]).await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(
        ran.out,
        format!(
            "✓ Kaeso \"local\" runs at http://localhost:{port}.\nIt is in your instance list as \"local\" and is the current instance.\n\nOpen this link to create the first user:\n  http://localhost:{port}/setup#token=first-start\n"
        )
    );
    assert_eq!(
        ran.err,
        format!(
            "Installing Kaeso \"local\" on port {port}…\nDownloading Kaeso's images…\nCreating the master key…\nStarting Kaeso \"local\"; the first start can take a few minutes…\n"
        )
    );

    let env = machine.file("local", ".env");
    assert_eq!(setting(&env, "COMPOSE_PROJECT_NAME"), "kaeso-local");
    assert_eq!(setting(&env, "KAESO_DOMAIN"), ":80");
    assert_eq!(
        setting(&env, "KAESO_PUBLIC_URL"),
        format!("http://localhost:{port}")
    );
    assert_eq!(setting(&env, "EDGE_SUBNET"), "172.30.83.0/24");
    let passwords: Vec<&str> = [
        "POSTGRES_PASSWORD",
        "POSTGRES_SUPERUSER_PASSWORD",
        "CLICKHOUSE_PASSWORD",
        "VALKEY_PASSWORD",
    ]
    .iter()
    .map(|key| setting(&env, key))
    .collect();
    for (i, password) in passwords.iter().enumerate() {
        assert_eq!(password.len(), 48);
        assert!(!passwords[..i].contains(password));
    }
    assert_eq!(mode(&machine.install("local").join(".env")), 0o600);
    assert_eq!(machine.file("local", "compose.yaml"), compose("1.4.0"));
    assert_eq!(
        machine.file("local", "compose.override.yaml"),
        format!("services:\n  caddy:\n    ports: !override\n      - \"127.0.0.1:{port}:80\"\n")
    );
    assert_eq!(
        machine.file("local", "master-keys"),
        "1:c29tZSBrZXkgbWF0ZXJpYWw\n"
    );
    let dir = machine.install("local");
    if cfg!(target_os = "linux") {
        assert_eq!(setting(&env, "COMPOSE_PROFILES"), "updater");
        assert_eq!(setting(&env, "KAESO_UPDATER_TOKEN").len(), 96);
        assert_eq!(setting(&env, "KAESO_DIR"), dir.display().to_string());
    } else {
        assert!(!env.contains("KAESO_UPDATER_TOKEN"));
    }
    let owned = machine.calls().iter().any(|call| {
        call.starts_with(&format!(
            "run --rm --user 0:0 --volume {}:/kaeso --entrypoint sh ghcr.io/logicplanes/kaeso-console:1.4.0@sha256:def -c chown 65532:",
            dir.display()
        ))
    });
    if cfg!(target_os = "macos") {
        assert!(!owned);
        assert_eq!(mode(&dir.join("master-keys")), 0o400);
    } else {
        assert!(owned);
    }
    assert!(
        machine
            .calls()
            .contains(&"compose up --detach --wait --wait-timeout 900 gateway postgres".to_owned())
    );

    let list = machine.list();
    assert_eq!(list["instances"][0]["name"], "local");
    assert_eq!(
        list["instances"][0]["url"],
        format!("http://localhost:{port}")
    );
    assert_eq!(list["current"], list["instances"][0]["id"]);
}

#[tokio::test]
async fn several_installs_run_side_by_side_under_their_names_and_ports() {
    let machine = Machine::new("several").await;
    let (first, second) = (free_port(), free_port());
    let ran = machine
        .run(&["up", "--port", &first.to_string(), "--json"])
        .await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    let events: Vec<Value> = ran
        .err
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(
        events,
        [
            json!({ "event": "installing", "name": "local", "port": first }),
            json!({ "event": "pulling" }),
            json!({ "event": "starting" }),
        ]
    );
    let up = ran.json();
    assert_eq!(up["name"], "local");
    assert_eq!(up["created"], true);
    assert_eq!(up["state"], "running");
    assert_eq!(up["version"], "1.4.0");
    assert_eq!(up["port"], first);
    assert_eq!(up["project"], "kaeso-local");
    assert_eq!(up["opened"], false);
    assert_eq!(
        up["setup_url"],
        format!("http://localhost:{first}/setup#token=first-start")
    );
    assert_eq!(up["instance"]["current"], true);

    machine.set("networks", "172.30.83.0/24 \n");
    let ran = machine
        .run(&[
            "up",
            "work",
            "--port",
            &second.to_string(),
            "--version",
            "1.3.0",
            "--no-use",
            "--no-updater",
        ])
        .await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(ran.out.contains(&format!(
        "✓ Kaeso \"work\" runs at http://localhost:{second}.\nIt is in your instance list as \"work\"; make it the current one with `kaeso instance use work`."
    )));
    let env = machine.file("work", ".env");
    assert_eq!(setting(&env, "COMPOSE_PROJECT_NAME"), "kaeso-work");
    assert_eq!(setting(&env, "EDGE_SUBNET"), "10.83.30.0/24");
    assert!(!env.contains("KAESO_UPDATER_TOKEN"));
    assert_eq!(machine.file("work", "compose.yaml"), compose("1.3.0"));

    let listed = machine.run(&["local", "list"]).await;
    assert_eq!(
        listed.out,
        format!(
            "   NAME   STATE    ADDRESS                 VERSION\n*  local  running  http://localhost:{first}  1.4.0\n   work   running  http://localhost:{second}  1.3.0\n"
        )
    );
    let listed = machine.run(&["local", "ls", "--json"]).await.json();
    assert_eq!(listed["installs"][1]["name"], "work");
    assert_eq!(listed["installs"][1]["instance"]["current"], false);

    let taken = machine
        .run(&["up", "third", "--port", &first.to_string()])
        .await;
    assert_eq!(taken.code, 7);
    assert_eq!(
        taken.err,
        format!(
            "Error: Port {first} belongs to the local install \"local\".\nGive another port with --port, or leave it out and kaeso takes a free one.\n"
        )
    );

    let down = machine.run(&["down", "--instance", "work"]).await;
    assert_eq!(
        down.out,
        "✓ Kaeso \"work\" is stopped. Its data is kept; start it again with `kaeso up work`.\n"
    );
    let status = machine
        .run(&["status", "-i", "work", "--json"])
        .await
        .json();
    assert_eq!(status["state"], "stopped");
    assert_eq!(status["services"], json!([]));
    let status = machine.run(&["status", "--json"]).await.json();
    assert_eq!(status["name"], "local");
    assert_eq!(status["state"], "running");
    assert_eq!(
        status["services"][2],
        json!({ "name": "gateway", "state": "running", "health": "healthy", "exit_code": null })
    );
}

#[tokio::test]
async fn an_install_beside_the_current_instance_is_current_only_in_an_empty_list() {
    let machine = Machine::new("no-use").await;
    let up = async |name: &str| {
        let up = machine.run(&["up", name, "--no-use", "--json"]).await;
        assert_eq!(up.code, 0, "{}", up.err);
        up.json()["instance"]["current"].clone()
    };
    assert_eq!(up("first").await, true);
    assert_eq!(up("second").await, false);
    let list = machine.list();
    assert_eq!(list["current"], list["instances"][0]["id"]);

    let removed = machine.run(&["local", "remove", "first", "--yes"]).await;
    assert_eq!(removed.code, 0, "{}", removed.err);
    assert_eq!(up("third").await, false);
    assert_eq!(machine.list()["current"], Value::Null);
}

#[tokio::test]
async fn status_shows_the_install_and_each_service() {
    let machine = Machine::new("status").await;
    let port = free_port();
    assert_eq!(
        machine.run(&["up", "--port", &port.to_string()]).await.code,
        0
    );
    let status = machine.run(&["status"]).await;
    let dir = machine.install("local");
    let updates = if cfg!(target_os = "linux") {
        "by the updater, from the console"
    } else {
        "with `kaeso update`"
    };
    assert_eq!(
        status.out,
        format!(
            "Kaeso \"local\" runs at http://localhost:{port}.\n\nVersion        1.4.0\nFolder         {}\nUpdates        {updates}\nLocal servers  not reachable; `kaeso local servers on` allows them\nInstance       local, the current one\n\nSERVICE     STATE\ncaddy       running\ncaddy-init  finished\ngateway     running\npostgres    running\n",
            dir.display()
        )
    );
    machine.set("unhealthy", "");
    let status = machine.run(&["status"]).await;
    assert!(status.out.starts_with(&format!(
        "Kaeso \"local\" at http://localhost:{port} isn't healthy; `kaeso logs` shows why.\n"
    )));
    assert!(
        status
            .out
            .ends_with("gateway     not healthy\npostgres    running\n")
    );
    assert_eq!(status.code, 10);
    assert_eq!(
        status.err,
        "Error: Kaeso \"local\" isn't healthy: gateway.\n`kaeso logs -i local` shows why; `kaeso up local` starts what is missing.\n"
    );
}

#[tokio::test]
async fn up_again_only_starts_and_restart_names_what_it_restarted() {
    let machine = Machine::new("again").await;
    let port = free_port().to_string();
    assert_eq!(machine.run(&["up", "--port", &port]).await.code, 0);
    machine.set("set-up", "");
    machine.forget_calls();
    let again = machine.run(&["up"]).await;
    assert_eq!(again.err, "Starting Kaeso \"local\"…\n");
    assert_eq!(
        again.out,
        format!("✓ Kaeso \"local\" runs at http://localhost:{port}.\n")
    );
    let calls = machine.calls();
    assert!(!calls.iter().any(|call| call.starts_with("compose pull")));
    assert!(!calls.iter().any(|call| call.starts_with("run ")));

    let other = machine.run(&["up", "local", "--port", "1"]).await;
    assert_eq!(other.code, 7);
    assert_eq!(
        other.err,
        format!(
            "Error: Kaeso \"local\" is installed already and answers on port {port}.\nLeave --port out to start it, or give another name to install a second Kaeso on port 1.\n"
        )
    );

    machine.forget_calls();
    let restarted = machine.run(&["restart", "gateway", "caddy"]).await;
    assert_eq!(
        restarted.out,
        "✓ Restarted gateway, caddy of Kaeso \"local\".\n"
    );
    assert!(
        machine
            .calls()
            .contains(&"compose restart gateway caddy".to_owned())
    );
    let all = machine.run(&["restart", "--json"]).await.json();
    assert_eq!(all["state"], "running");
    assert_eq!(all["restarted"], json!([]));
    let unknown = machine.run(&["restart", "redis"]).await;
    assert_eq!(unknown.code, 2);
    assert_eq!(
        unknown.err,
        "Error: Kaeso has no service \"redis\".\nIts services are: caddy, caddy-init, gateway, postgres.\n"
    );
}

#[tokio::test]
async fn logs_follow_services_and_are_lines_of_json_for_agents() {
    let machine = Machine::new("logs").await;
    assert_eq!(
        machine
            .run(&["up", "--port", &free_port().to_string()])
            .await
            .code,
        0
    );
    machine.forget_calls();
    let logs = machine
        .run(&[
            "logs", "gateway", "-f", "--tail", "20", "--since", "10m", "-t",
        ])
        .await;
    assert_eq!(logs.code, 0, "{}", logs.err);
    assert!(logs.out.starts_with("gateway-1  | {\"level\":\"INFO\""));
    assert!(
        machine.calls().contains(
            &"compose logs --tail 20 --follow --timestamps --since 10m gateway".to_owned()
        )
    );
    machine.set("interrupted", "130");
    for args in [&["logs", "-f"][..], &["--json", "logs", "-f"]] {
        let stopped = machine.run(args).await;
        assert_eq!((stopped.code, stopped.err.as_str()), (0, ""));
    }
    let failed = machine.run(&["logs"]).await;
    assert_eq!(
        (failed.code, failed.err.as_str()),
        (1, "Error: Docker couldn't show the logs.\n")
    );
    std::fs::remove_file(machine.fake.join("interrupted")).unwrap();
    let logs = machine.run(&["logs", "--json"]).await;
    let lines: Vec<Value> = logs
        .out
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(
        lines,
        [
            json!({ "service": "gateway", "line": "{\"level\":\"INFO\",\"message\":\"listening\"}" }),
            json!({ "service": "caddy", "line": "serving" }),
        ]
    );
    assert!(
        machine
            .calls()
            .contains(&"compose logs --tail 100 --no-color".to_owned())
    );

    machine.set("no-caddy", "");
    let missing = machine.run(&["logs", "gateway", "caddy"]).await;
    assert_eq!((missing.code, missing.out.as_str()), (1, ""));
    assert_eq!(
        missing.err,
        "Error: The service caddy of Kaeso \"local\" has no container, so it has no log.\nStart what is missing with `kaeso up local`.\n"
    );

    assert_eq!(machine.run(&["down"]).await.code, 0);
    machine.forget_calls();
    for args in [&["logs"][..], &["logs", "gateway", "-f"]] {
        let stopped = machine.run(args).await;
        assert_eq!((stopped.code, stopped.out.as_str()), (1, ""));
        assert_eq!(
            stopped.err,
            "Error: Kaeso \"local\" isn't running.\nIts logs went with its containers; start it with `kaeso up local`.\n"
        );
    }
    let stopped = machine.run(&["logs", "--json"]).await;
    assert_eq!(stopped.error()["code"], "failed");
    assert!(
        !machine
            .calls()
            .iter()
            .any(|call| call.starts_with("compose logs"))
    );
}

#[tokio::test]
async fn admin_runs_the_instance_s_operator_commands() {
    let machine = Machine::new("admin").await;
    assert_eq!(
        machine
            .run(&["up", "--port", &free_port().to_string()])
            .await
            .code,
        0
    );
    let ran = machine
        .run(&[
            "admin",
            "user",
            "sign-in-link",
            "owner@example.com",
            "--hours",
            "2",
        ])
        .await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(
        ran.out,
        "kaeso-instance ran: user sign-in-link owner@example.com --hours 2\n"
    );
    let help = machine.run(&["admin", "help"]).await;
    assert_eq!(help.out, "kaeso-instance ran: --help\n");
    let passed = machine.run(&["admin", "user", "list", "--json"]).await;
    assert_eq!(passed.out, "kaeso-instance ran: user list --json\n");
    let ran = machine
        .run(&["--json", "admin", "master-key", "generate"])
        .await;
    assert_eq!(
        ran.json(),
        json!({ "exit_code": 0, "stdout": "kaeso-instance ran: master-key generate\n", "stderr": "" })
    );
    let refused = machine
        .run(&["admin", "user", "reset-2fa", "nobody@example.com"])
        .await;
    assert_eq!(refused.code, 1);
    assert_eq!(
        refused.err,
        "No account matches.\nError: The command ended with exit code 3.\n"
    );
    let refused = machine
        .run(&["--json", "admin", "user", "reset-2fa", "nobody@example.com"])
        .await;
    assert_eq!(refused.error()["hint"], "No account matches.");

    assert_eq!(machine.run(&["down"]).await.code, 0);
    let stopped = machine.run(&["admin", "setup-link"]).await;
    assert_eq!(stopped.code, 1);
    assert_eq!(
        stopped.err,
        "Error: Kaeso \"local\" isn't running.\nStart it with `kaeso up local`.\n"
    );
    assert_eq!(machine.run(&["up"]).await.code, 0);
    let nothing = machine.run(&["admin"]).await;
    assert_eq!(nothing.out, "kaeso-instance ran: --help\n");
    let topic = machine.run(&["admin", "help", "user"]).await;
    assert_eq!(topic.out, "kaeso-instance ran: user --help\n");
}

#[tokio::test]
async fn update_moves_to_the_newest_release_and_keeps_the_one_before() {
    let machine = Machine::new("update").await;
    let port = free_port().to_string();
    let ran = machine
        .run(&["up", "--port", &port, "--version", "1.3.0"])
        .await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    machine.forget_calls();

    let tampered = machine.run(&["update", "--version", "1.3.9"]).await;
    assert_eq!(tampered.code, 1);
    assert!(tampered.err.contains(
        "Error: The downloaded release doesn't match its manifest, so nothing was changed.\n"
    ));
    let missing = machine.run(&["update", "--version", "7.0.0"]).await;
    assert_eq!(missing.code, 6);
    assert!(missing.err.contains("Error: Kaeso has no release 7.0.0.\n"));
    assert_eq!(machine.file("local", "compose.yaml"), compose("1.3.0"));

    machine.set("refuses", "");
    let refused = machine.run(&["update"]).await;
    assert_eq!(refused.code, 1);
    assert!(refused.err.contains(
        "Error: Kaeso 1.4.0 refused this install's settings, so \"local\" stays on 1.3.0.\n"
    ));
    assert!(
        refused
            .err
            .ends_with("Docker said: Error: configuration: smtp.port is not a port\n")
    );
    assert_eq!(machine.file("local", "compose.yaml"), compose("1.3.0"));
    assert!(
        !machine
            .install("local")
            .join("compose.yaml.previous")
            .exists()
    );
    std::fs::remove_file(machine.fake.join("refuses")).unwrap();

    let updated = machine.run(&["update"]).await;
    assert_eq!(updated.code, 0, "{}", updated.err);
    assert_eq!(
        updated.err,
        "Finding the newest version…\nUpdating Kaeso \"local\" from 1.3.0 to 1.4.0…\nDownloading Kaeso's images…\n"
    );
    assert_eq!(
        updated.out,
        format!(
            "✓ Kaeso \"local\" is on 1.4.0 now and runs at http://localhost:{port}.\nWhat changed: https://github.com/logicplanes/kaeso/releases/tag/v1.4.0\n"
        )
    );
    assert_eq!(machine.file("local", "compose.yaml"), compose("1.4.0"));
    assert_eq!(
        machine.file("local", "compose.yaml.previous"),
        compose("1.3.0")
    );
    let calls = machine.calls();
    let position = |call: &str| calls.iter().rposition(|c| c == call).unwrap();
    assert!(
        position("compose pull") < position("compose run --rm --no-deps -T gateway config check")
    );
    assert!(
        position("compose run --rm --no-deps -T gateway config check")
            < position("compose up --detach --wait --wait-timeout 900 gateway postgres")
    );
    assert!(
        position("compose up --detach --wait --wait-timeout 900 gateway postgres")
            < position("compose up --detach --no-deps --wait --wait-timeout 900 caddy caddy-init"),
        "Caddy answers until the new gateway runs"
    );

    let already = machine.run(&["update", "--json"]).await.json();
    assert_eq!(
        already,
        json!({
            "name": "local", "url": format!("http://localhost:{port}"), "from": "1.4.0",
            "version": "1.4.0", "updated": false,
            "release_notes": "https://github.com/logicplanes/kaeso/releases/tag/v1.4.0",
        })
    );
    let back = machine.run(&["update", "--version", "1.3.0"]).await;
    assert_eq!(back.code, 7);
    assert!(
        back.err
            .contains("Error: Kaeso \"local\" is on 1.4.0, which is newer than 1.3.0.\n")
    );

    let by_hand = machine
        .run(&["update", "--version", "2.0.0", "--json"])
        .await;
    assert_eq!(by_hand.code, 11);
    assert_eq!(
        by_hand.error()["message"],
        "Kaeso 2.0.0 asks for steps by hand, so nothing was updated."
    );
    assert_eq!(
        by_hand.error()["hint"],
        "Read https://github.com/logicplanes/kaeso/releases/tag/v2.0.0, do what it lists, then run this again with --yes."
    );
    assert_eq!(machine.file("local", "compose.yaml"), compose("1.4.0"));
    let agreed = machine
        .run(&["update", "--version", "2.0.0", "--yes", "--json"])
        .await;
    assert_eq!(agreed.code, 0, "{}", agreed.err);
    assert_eq!(agreed.json()["from"], "1.4.0");
    assert_eq!(agreed.json()["updated"], true);
    assert_eq!(
        machine.run(&["status", "--json"]).await.json()["version"],
        "2.0.0"
    );
}

#[tokio::test]
async fn removing_an_install_needs_a_yes_and_deletes_it_everywhere() {
    let machine = Machine::new("remove").await;
    let (first, second) = (free_port().to_string(), free_port().to_string());
    assert_eq!(machine.run(&["up", "--port", &first]).await.code, 0);
    assert_eq!(
        machine.run(&["up", "work", "--port", &second]).await.code,
        0
    );
    machine.forget_calls();

    let asked = machine.run(&["local", "remove", "work"]).await;
    assert_eq!(asked.code, 11);
    assert_eq!(
        asked.err,
        "Error: Nothing was deleted.\nDeleting \"work\" deletes its users, keys, settings and request logs for good; pass --yes to do it without a question.\n"
    );
    assert!(machine.install("work").exists());
    assert!(machine.calls().is_empty());
    let asked = machine.run(&["local", "remove", "work", "--json"]).await;
    assert_eq!(asked.error()["code"], "cancelled");

    let removed = machine.run(&["local", "rm", "work", "--yes"]).await;
    assert_eq!(removed.code, 0, "{}", removed.err);
    assert_eq!(removed.err, "Deleting Kaeso \"work\"…\n");
    assert_eq!(
        removed.out,
        "✓ Deleted Kaeso \"work\" and its data.\nNo instance is the current one now; choose one with `kaeso instance use <instance>`.\n"
    );
    assert!(
        machine
            .calls()
            .contains(&"compose --profile * down --volumes --remove-orphans".to_owned())
    );
    assert!(!machine.install("work").exists());
    let list = machine.list();
    assert_eq!(list["instances"].as_array().unwrap().len(), 1);
    assert_eq!(list["instances"][0]["name"], "local");
    assert_eq!(list["current"], Value::Null);

    let removed = machine.run(&["local", "remove", "-y", "--json"]).await;
    assert_eq!(removed.json()["removed"]["name"], "local");
    assert_eq!(removed.json()["removed"]["version"], "1.4.0");
    let none = machine.run(&["status"]).await;
    assert_eq!(none.code, 3);
    assert_eq!(
        none.err,
        "Error: No Kaeso is installed on this machine yet.\nInstall and start one with `kaeso up`.\n"
    );
    assert_eq!(
        machine.run(&["local", "list"]).await.out,
        "No Kaeso is installed on this machine yet. Install and start one with `kaeso up`.\n"
    );
}

#[tokio::test]
async fn docker_that_is_missing_stopped_or_too_old_is_said_before_anything_is_written() {
    let machine = Machine::new("docker").await;
    machine.set("stopped", "");
    let stopped = machine.run(&["up"]).await;
    assert_eq!(stopped.code, 1);
    assert!(stopped.err.contains("Error: Docker isn't running.\n"));
    if cfg!(target_os = "linux") {
        assert!(stopped.err.starts_with(
            "Docker isn't running; starting Docker Engine, which can take a minute… The system may ask for your password.\n"
        ));
        assert_eq!(machine.programs(), ["systemctl start docker"], "never sudo");
    }
    std::fs::remove_file(machine.fake.join("stopped")).unwrap();

    machine.set("compose-version", "2.20.1\n");
    let old = machine.run(&["up", "--json"]).await;
    assert_eq!(
        old.error()["message"],
        "Kaeso needs Docker Compose 2.24 or newer; this is 2.20.1."
    );
    std::fs::remove_file(machine.fake.join("compose-version")).unwrap();

    let mut command = machine.command(&["up"]);
    command.env("PATH", "/nowhere");
    let missing = Ran::of(command.output().await.unwrap());
    assert_eq!(missing.code, 1);
    assert!(
        missing
            .err
            .starts_with("Error: Docker isn't installed, and a local Kaeso runs in it.\n")
    );

    machine.set("volumes", "kaeso-local_postgres\n");
    let left = machine.run(&["up"]).await;
    assert_eq!(left.code, 7);
    assert_eq!(
        left.err,
        "Error: Docker still holds the data of an earlier install named \"local\", without the passwords that open it.\nTake another name, or delete that data with `docker compose -p kaeso-local down -v` and run this again.\n"
    );
    assert!(!machine.config.join("local").exists());
}

#[tokio::test]
async fn a_taken_port_a_full_disk_and_an_unhealthy_service_each_say_what_to_do() {
    let machine = Machine::new("trouble").await;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let taken = listener.local_addr().unwrap().port();
    let ran = machine.run(&["up", "--port", &taken.to_string()]).await;
    assert_eq!(ran.code, 7);
    assert_eq!(
        ran.err,
        format!(
            "Error: Port {taken} on this machine is taken by another program.\nGive another port with --port, or leave it out and kaeso takes a free one.\n"
        )
    );
    assert!(!machine.config.join("local").exists());

    machine.set(
        "pull-fails",
        "failed to register layer: write /usr/bin/clickhouse: no space left on device\n",
    );
    let port = free_port().to_string();
    let full = machine.run(&["up", "--port", &port]).await;
    assert_eq!(full.code, 1);
    assert!(full.err.contains(
        "Error: Docker's disk is full.\nFree space, for example with `docker system prune`, or give Docker Desktop a larger disk in its settings, then run this again.\n"
    ));
    machine.set(
        "pull-fails",
        "toomanyrequests: You have reached your pull rate limit.\n",
    );
    let limited = machine
        .run(&["update", "--version", "2.0.0", "--yes", "--json"])
        .await;
    assert_eq!(limited.code, 8);
    assert_eq!(limited.error()["code"], "rate_limited");
    assert_eq!(machine.file("local", "compose.yaml"), compose("1.4.0"));
    std::fs::remove_file(machine.fake.join("pull-fails")).unwrap();

    machine.set(
        "up-fails",
        "failed to create network kaeso-local_edge: Error response from daemon: invalid pool request: Pool overlaps with other one on this address space\n",
    );
    let moved = machine.run(&["up"]).await;
    assert_eq!(moved.code, 0, "{}", moved.err);
    assert_eq!(
        setting(&machine.file("local", ".env"), "EDGE_SUBNET"),
        "10.83.30.0/24"
    );

    assert_eq!(machine.run(&["down"]).await.code, 0);
    machine.set(
        "up-fails",
        "Error response from daemon: Bind for 127.0.0.1:1 failed: port is already allocated\n",
    );
    let bound = machine.run(&["up"]).await;
    assert_eq!(bound.code, 7);
    assert!(bound.err.contains(&format!(
        "Error: Port {port} on this machine is taken by another program.\nKaeso \"local\" answers on that port. Stop the other program, then run `kaeso up local` again.\n"
    )));

    machine.set("up-fails", "container kaeso-local-gateway-1 is unhealthy\n");
    let unhealthy = machine.run(&["up", "--json"]).await;
    assert_eq!(unhealthy.code, 1);
    assert_eq!(
        unhealthy.error()["message"],
        "Kaeso \"local\" didn't start."
    );
    assert_eq!(
        unhealthy.error()["hint"],
        "`kaeso logs -i local` shows more; fix the cause, then run `kaeso up local` again.\nDocker said: container kaeso-local-gateway-1 is unhealthy"
    );
}

// What Docker lists at each step of a slow start. The next one comes once kaeso has looked twice.
fn slowly(steps: &[&str]) -> String {
    let mut script = String::from(
        "looked() { grep -c 'format.*com.docker.compose.oneoff' \"$state/calls\"; }\n",
    );
    for step in steps {
        let mut listing = String::new();
        for service in step.split(", ") {
            let (name, status) = service.split_once(' ').unwrap();
            let state = if status == "Created" {
                "created"
            } else {
                "running"
            };
            listing.push_str(&format!(
                "kaeso-local\t{name}\t{state}\t{status}\timage\tid\tkaeso-local-{name}-1\n"
            ));
        }
        script.push_str(&format!(
            "cat >\"$state/listing.new\" <<'END'\n{listing}END\n\
             mv \"$state/listing.new\" \"$state/listing\"\n\
             before=$(looked); while [ $(looked) -lt $((before + 2)) ]; do sleep 0.05; done\n"
        ));
    }
    script.push_str("rm \"$state/listing\"\n");
    script
}

#[tokio::test]
async fn a_network_caddy_is_still_in_is_replaced_together_with_caddy() {
    let refused = "echo 'network kaeso-local_edge has active endpoints' >&2; exit 1";
    // Since 5.7, Compose keeps the network, says so and ends well.
    let kept = "echo 'level=warning msg=\"network kaeso-local_edge config has changed but it is still used by caddy: not recreated\"' >&2";
    for (name, said) in [("network-refused", refused), ("network-kept", kept)] {
        replaced_with_caddy(name, said).await;
    }
}

async fn replaced_with_caddy(name: &str, said: &str) {
    let machine = Machine::new(name).await;
    machine.set(
        "at-up",
        &format!("case \"$*\" in *caddy*) grep -q '^compose rm ' \"$state/calls\" || {{ echo 'container gateway is not connected to the network' >&2; exit 1; }} ;; *) {said} ;; esac\n"),
    );
    let ran = machine.run(&["up", "--no-updater"]).await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    let ups: Vec<String> = machine
        .calls()
        .into_iter()
        .filter(|call| call.starts_with("compose up ") || call.starts_with("compose rm "))
        .collect();
    assert_eq!(
        ups,
        [
            "compose up --detach --wait --wait-timeout 900 gateway postgres",
            "compose rm --stop --force gateway caddy caddy-init",
            "compose up --detach --wait --wait-timeout 900 gateway postgres caddy caddy-init",
        ]
    );
}

#[tokio::test]
async fn a_service_somebody_added_to_a_changed_network_is_named_and_kept() {
    let machine = Machine::new("added").await;
    machine.set("tunnel", "");
    machine.set(
        "at-up",
        "case \"$*\" in *caddy*) echo 'Error response from daemon: container tunnel1 is not connected to the network kaeso-local_edge' >&2 ;; *) echo 'network kaeso-local_edge has active endpoints' >&2 ;; esac; exit 1\n",
    );
    let ran = machine.run(&["up", "--no-updater"]).await;
    assert_ne!(ran.code, 0);
    assert!(
        ran.err
            .contains("network kaeso-local_edge changed, and the service tunnel,"),
        "{}",
        ran.err
    );
    assert!(
        ran.err.contains("docker compose rm --stop tunnel"),
        "{}",
        ran.err
    );
    let removed: Vec<String> = machine
        .calls()
        .into_iter()
        .filter(|call| call.starts_with("compose rm ") || call.starts_with("compose down"))
        .collect();
    assert_eq!(
        removed,
        ["compose rm --stop --force gateway caddy caddy-init"]
    );
}

const SLOW: [&str; 3] = [
    "postgres Up 1 second (health: starting), gateway Created, caddy Created",
    "postgres Up 9 seconds (healthy), gateway Up 1 second (health: starting), caddy Created",
    "postgres Up 9 seconds (healthy), gateway Up 9 seconds (healthy), caddy Up 1 second (health: starting)",
];

#[tokio::test]
async fn a_slow_start_says_what_it_waits_for_as_that_changes() {
    let machine = Machine::new("slow").await;
    // Caddy starts on its own, once the others run.
    let caddy = slowly(&SLOW[2..]);
    let others = slowly(&SLOW[..2]);
    machine.set(
        "at-up",
        &format!("case \"$*\" in *--no-deps*)\n{caddy};;\n*)\n{others};;\nesac\n"),
    );
    let ran = machine.run(&["up", "--no-updater"]).await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    let (_, waits) = ran.err.split_once("a few minutes…\n").unwrap();
    assert_eq!(
        waits,
        "Waiting for the databases (postgres)…\n\
         Waiting for the gateway, which sets up the database first…\n\
         Waiting for caddy…\n"
    );

    machine.set("at-up", "sleep 2\n");
    let ran = machine.run(&["up", "--json"]).await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert_eq!(
        ran.err, "{\"event\":\"starting\"}\n",
        "scripts read the same as before"
    );
    assert_eq!(ran.json()["state"], "running");
}

#[tokio::test]
async fn a_start_that_gives_up_names_what_it_waited_for() {
    let machine = Machine::new("gave-up").await;
    let mut script = slowly(&SLOW[1..2]);
    script.push_str("echo 'context deadline exceeded' >&2\nexit 1\n");
    machine.set("at-up", &script);
    let ran = machine.run(&["up", "--no-updater"]).await;
    assert_eq!(ran.code, 1);
    let said = ran
        .err
        .lines()
        .find(|line| line.starts_with("Error: "))
        .unwrap();
    let rest = said
        .strip_prefix("Error: Kaeso \"local\" didn't start: after ")
        .unwrap_or_else(|| panic!("{said}"));
    assert!(
        rest.ends_with(" s, it still waited for the gateway, which sets up the database first."),
        "{said}"
    );
    assert!(
        ran.err.contains("`kaeso logs -i local` shows more"),
        "{}",
        ran.err
    );
}

#[tokio::test]
async fn the_install_is_the_named_one_the_current_instance_s_or_the_only_one() {
    let machine = Machine::new("choose").await;
    let none = machine.run(&["down"]).await;
    assert_eq!(none.code, 3);
    let (first, second) = (free_port().to_string(), free_port().to_string());
    assert_eq!(machine.run(&["up", "--port", &first]).await.code, 0);
    assert_eq!(
        machine.run(&["status", "--json"]).await.json()["name"],
        "local"
    );
    assert_eq!(
        machine.run(&["up", "work", "--port", &second]).await.code,
        0
    );
    assert_eq!(
        machine.run(&["status", "--json"]).await.json()["name"],
        "work"
    );
    let by_address = machine
        .run(&[
            "status",
            "--json",
            "-i",
            &format!("http://localhost:{first}"),
        ])
        .await;
    assert_eq!(by_address.json()["name"], "local");
    let mut command = machine.command(&["status", "--json"]);
    command.env("KAESO_INSTANCE", "local");
    assert_eq!(
        Ran::of(command.output().await.unwrap()).json()["name"],
        "local"
    );

    assert_eq!(
        machine
            .run(&["instance", "remove", "work", "--yes"])
            .await
            .code,
        0
    );
    let unclear = machine.run(&["status"]).await;
    assert_eq!(unclear.code, 3);
    assert_eq!(
        unclear.err,
        "Error: Several installs are on this machine, and the current instance is none of them.\nName one with --instance or KAESO_INSTANCE: local, work.\n"
    );
    let unknown = machine.run(&["logs", "-i", "nope"]).await;
    assert_eq!(unknown.code, 3);
    assert_eq!(
        unknown.err,
        "Error: \"nope\" isn't an install on this machine.\nThe installs here are: local, work. `kaeso local list` shows them.\n"
    );
    let back = machine.run(&["up", "work"]).await;
    assert_eq!(back.code, 0, "{}", back.err);
    assert!(
        back.out
            .contains("It is in your instance list as \"work\" and is the current instance.\n")
    );
    let bad = machine.run(&["up", "Work Laptop"]).await;
    assert_eq!(bad.code, 2);
}

#[tokio::test]
async fn every_local_command_has_help_in_three_languages() {
    let machine = Machine::new("help").await;
    for (lang, usage, about) in [
        (
            "en",
            "Usage:",
            "Start a Kaeso on this machine with Docker; the first time, install it",
        ),
        (
            "de",
            "Aufruf:",
            "Ein Kaeso auf diesem Rechner mit Docker starten; beim ersten Mal installieren",
        ),
        (
            "zh",
            "用法：",
            "用 Docker 在本机启动 Kaeso；首次运行时会先安装",
        ),
    ] {
        let mut command = machine.command(&["--help"]);
        command.env("KAESO_LANG", lang);
        let root = Ran::of(command.output().await.unwrap());
        assert!(root.out.contains(about), "{}", root.out);
        for name in [
            "up", "down", "restart", "status", "logs", "update", "admin", "local",
        ] {
            let mut command = machine.command(&[name, "--help"]);
            command.env("KAESO_LANG", lang);
            let help = Ran::of(command.output().await.unwrap());
            assert_eq!(help.code, 0);
            assert!(help.out.contains(usage), "{}", help.out);
        }
    }
}

#[tokio::test]
async fn an_engine_that_opens_local_ports_to_the_network_is_named_at_install() {
    let machine = Machine::new("loopback").await;
    machine.set("engine-version", "27.5.1\n");
    let ran = machine
        .run(&["up", "--port", &free_port().to_string()])
        .await;
    assert_eq!(ran.code, 0, "{}", ran.err);
    let warned = ran.err.contains(
        "Docker 27.5.1 lets other machines on your network reach ports meant for this machine only. Update Docker to 28 or newer.\n",
    );
    assert_eq!(warned, !cfg!(target_os = "macos"));
    let again = machine.run(&["up"]).await;
    assert!(!again.err.contains("Docker 27.5.1"));
}

#[path = "local/apps.rs"]
mod apps;
#[path = "local/computer.rs"]
mod computer;
#[path = "local/events.rs"]
mod events;
#[path = "local/looking.rs"]
mod looking;

mod beside_the_updater {
    use std::time::Duration;

    use super::*;

    const FIRST: &str = "compose up --detach --wait --wait-timeout 900 gateway postgres";
    const LAST: &str = "compose up --detach --wait --wait-timeout 900 updater";
    const FORGET: &str = "compose run --rm --no-deps -T --user 65532:65532 updater-init sh -c";

    fn record(to: &str, state: &str, step: &str) -> String {
        let started = time::OffsetDateTime::now_utc()
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap();
        serde_json::to_string_pretty(&json!({
            "job": {
                "id": format!("upd_{to}"), "from": "1.3.0", "to": to, "state": state, "step": step,
                "reason": null, "detail": null, "started_at": started, "finished_at": null,
            },
            "switched": [],
        }))
        .unwrap()
    }

    // An install on 1.3.0 whose updater runs.
    async fn install(name: &str) -> Machine {
        let machine = Machine::new(name).await;
        machine.set("updates-itself", "");
        let port = free_port().to_string();
        let ran = machine
            .run(&["up", "--port", &port, "--version", "1.3.0"])
            .await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert_eq!(updater(&machine), "running");
        machine.forget_calls();
        machine
    }

    fn updater(machine: &Machine) -> String {
        std::fs::read_to_string(machine.fake.join("updater"))
            .unwrap_or_default()
            .trim()
            .to_owned()
    }

    // The updater goes on only with an update whose record says that it runs.
    fn set_aside(machine: &Machine) -> bool {
        let record = std::fs::read_to_string(machine.fake.join("job.json")).unwrap();
        let record: Value = serde_json::from_str(&record).unwrap();
        record["job"]["state"] == "failed" && record["job"]["set_aside"] == true
    }

    fn there(machine: &Machine, name: &str) -> bool {
        machine.fake.join(name).exists()
    }

    // The updater goes on by one step each time kaeso reads its record: the files next-1, next-2
    // and so on become the record, and `last` runs with the last of them.
    fn goes_on(machine: &Machine, records: &[String], last: &str) {
        machine.set("job.json", records.first().unwrap());
        for (i, record) in records.iter().enumerate().skip(1) {
            machine.set(&format!("next-{i}"), record);
        }
        let end = records.len() - 1;
        machine.set(
            "at-cp",
            &format!(
                "n=$(cat \"$state/reads\" 2>/dev/null || echo 0)\necho $((n + 1)) >\"$state/reads\"\n[ ! -f \"$state/next-$n\" ] || mv \"$state/next-$n\" \"$state/job.json\"\nif [ \"$n\" = {end} ]; then {last}; fi\n"
            ),
        );
    }

    fn position(calls: &[String], call: &str) -> usize {
        calls
            .iter()
            .position(|c| c.starts_with(call))
            .unwrap_or_else(|| panic!("no {call} in {calls:#?}"))
    }

    // Between the two calls the updater stands still.
    fn changed_only_while_it_stood_still(machine: &Machine, change: &str) {
        let calls = machine.calls();
        let changed = position(&calls, change);
        let before = calls[..changed].iter().rposition(|c| c == "stop updater1");
        let before = before.unwrap_or_else(|| panic!("not stopped before {change}: {calls:#?}"));
        assert!(
            !calls[before..changed]
                .iter()
                .any(|c| c == "start updater1" || c == LAST),
            "{calls:#?}"
        );
    }

    #[tokio::test]
    async fn update_waits_for_the_updater_and_ends_well_when_it_installed_the_release() {
        let machine = install("wait").await;
        let release = compose("1.4.0");
        machine.set("next-compose", &release);
        goes_on(
            &machine,
            &[
                record("1.4.0", "running", "migrating"),
                record("1.4.0", "succeeded", "online"),
            ],
            &format!(
                "cat \"$state/next-compose\" >'{}'; echo 1.4.0 >\"$state/running-kaeso-local\"",
                machine.install("local").join("compose.yaml").display()
            ),
        );
        let ran = machine.run(&["update"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert_eq!(
            ran.err,
            "Finding the newest version…\nThe updater is installing Kaeso 1.4.0 right now; waiting until it is done…\nUpdater: updating the database…\n"
        );
        assert_eq!(
            ran.out,
            "The updater has just installed 1.4.0, so Kaeso \"local\" is on it already.\n"
        );
        let calls = machine.calls();
        for never in ["compose up", "compose pull", "stop "] {
            assert!(!calls.iter().any(|c| c.starts_with(never)), "{calls:#?}");
        }
        assert_eq!(updater(&machine), "running");
    }

    #[tokio::test]
    async fn update_goes_on_after_an_update_of_the_updater_that_did_not_work_out() {
        let machine = install("failed").await;
        goes_on(
            &machine,
            &[
                record("1.4.0", "running", "downloading"),
                record("1.4.0", "running", "switching"),
                record("1.4.0", "rolled_back", "switching"),
            ],
            ":",
        );
        let ran = machine.run(&["update", "--json"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        let events: Vec<Value> = ran
            .err
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let waiting = |step: &str| json!({ "event": "waiting_for_updater", "version": "1.4.0", "step": step });
        assert_eq!(events[..2], [waiting("downloading"), waiting("switching")]);
        assert_eq!(ran.json()["updated"], true);
        changed_only_while_it_stood_still(&machine, "compose pull");
        changed_only_while_it_stood_still(&machine, FIRST);
        let calls = machine.calls();
        assert!(position(&calls, FIRST) < position(&calls, LAST));
        assert_eq!(updater(&machine), "running");
    }

    #[tokio::test]
    async fn the_updater_is_waited_for_until_it_has_replaced_itself() {
        let machine = install("runner").await;
        machine.set("runner", "running");
        goes_on(
            &machine,
            &[
                record("1.3.0", "succeeded", "online"),
                record("1.3.0", "succeeded", "online"),
            ],
            "rm -f \"$state/runner\"",
        );
        let ran = machine.run(&["down"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert!(
            ran.err.contains("Updater: replacing itself…\n"),
            "{}",
            ran.err
        );
        assert!(!ran.err.contains("didn't install"), "{}", ran.err);
        changed_only_while_it_stood_still(&machine, "compose down");
    }

    #[tokio::test]
    async fn an_update_that_begins_while_the_updater_is_being_stopped_is_waited_for() {
        let machine = install("between").await;
        machine.set("begun", &record("1.4.0", "running", "verifying"));
        machine.set("over", &record("1.4.0", "failed", "verifying"));
        machine.set(
            "at-stop",
            "[ ! -f \"$state/begun\" ] || mv \"$state/begun\" \"$state/job.json\"\n",
        );
        machine.set(
            "at-start",
            "[ ! -f \"$state/over\" ] || mv \"$state/over\" \"$state/job.json\"\n",
        );
        let ran = machine.run(&["up"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        let calls = machine.calls();
        let first = position(&calls, "stop updater1");
        assert!(position(&calls, "start updater1") > first);
        assert!(position(&calls, FIRST) > position(&calls, "start updater1"));
        changed_only_while_it_stood_still(&machine, FIRST);
        assert_eq!(updater(&machine), "running");
    }

    #[tokio::test]
    async fn a_container_the_updater_made_but_did_not_start_yet_is_not_missed() {
        let machine = install("created").await;
        machine.set("job.json", &record("1.3.0", "succeeded", "online"));
        machine.set("runner", "created");
        machine.set(
            "at-cp",
            "if [ -f \"$state/once\" ]; then rm -f \"$state/runner\"; else touch \"$state/once\"; fi\n",
        );
        let ran = machine.run(&["up"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert!(
            ran.err.contains("Updater: replacing itself…\n"),
            "{}",
            ran.err
        );
        changed_only_while_it_stood_still(&machine, FIRST);

        // One nobody can remove is in nobody's way: its updater is gone.
        machine.set("runner", "created");
        machine.set("at-cp", "[ \"$(cat \"$state/updater\")\" = running ] && mv \"$state/runner\" \"$state/hidden\" 2>/dev/null\n[ \"$(cat \"$state/updater\")\" != exited ] || mv \"$state/hidden\" \"$state/runner\" 2>/dev/null\n");
        machine.set("rm-fails", "");
        machine.forget_calls();
        let ran = machine.run(&["up"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        let calls = machine.calls();
        assert_eq!(calls.iter().filter(|c| *c == "rm runner1").count(), 3);
    }

    #[tokio::test]
    async fn an_updater_that_died_in_an_update_gets_to_end_it() {
        let machine = install("died").await;
        machine.set("updater", "exited");
        machine.set("job.json", &record("1.4.0", "running", "migrating"));
        machine.set("over", &record("1.4.0", "rolled_back", "migrating"));
        machine.set(
            "at-start",
            "[ ! -f \"$state/over\" ] || mv \"$state/over\" \"$state/job.json\"\n",
        );
        let ran = machine.run(&["restart"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert!(
            ran.err.starts_with(
                "The updater stopped while it installed Kaeso 1.4.0; starting it again, so it finishes or undoes that…\n"
            ),
            "{}",
            ran.err
        );
        assert!(!ran.err.contains("set aside"), "{}", ran.err);
        changed_only_while_it_stood_still(&machine, "compose restart");
        assert!(machine.calls().contains(&"compose restart caddy caddy-init docker-filter docker-proxy gateway postgres updater-init".to_owned()));
        assert_eq!(updater(&machine), "running");
    }

    #[tokio::test]
    async fn an_update_nobody_can_end_is_set_aside_with_the_compose_file_it_wrote() {
        let machine = install("dead").await;
        for name in ["updater-broken", "flag"] {
            machine.set(name, "");
        }
        machine.set("updater", "exited");
        // `docker start` is refused as well.
        machine.set("at-start", "echo exited >\"$state/updater\"\n");
        let halfway = |applying: &str| {
            let mut job: Value =
                serde_json::from_str(&record("1.4.0", "running", "downloading")).unwrap();
            job["applying"] = json!(applying);
            serde_json::to_string_pretty(&job).unwrap()
        };
        machine.set("job.json", &halfway("written"));
        machine.set("compose.yaml.previous", &compose("1.3.0"));
        std::fs::write(
            machine.install("local").join("compose.yaml"),
            compose("1.4.0"),
        )
        .unwrap();
        let ran = machine.run(&["up"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert!(
            ran.err.contains(
                "The updater never finished installing Kaeso 1.4.0, so its update is set aside.\n"
            ),
            "{}",
            ran.err
        );
        assert!(!there(&machine, "flag"));
        assert!(set_aside(&machine));
        assert_eq!(machine.file("local", "compose.yaml"), compose("1.3.0"));

        machine.set("updater", "exited");
        machine.set("job.json", &halfway("starting"));
        std::fs::write(
            machine.install("local").join("compose.yaml"),
            compose("1.4.0"),
        )
        .unwrap();
        assert_eq!(machine.run(&["up"]).await.code, 0);
        assert_eq!(
            machine.file("local", "compose.yaml"),
            compose("1.4.0"),
            "its new gateway may have changed the database"
        );

        machine.set("updater", "exited");
        machine.set("job.json", &halfway("written"));
        machine.set("run-fails", "no such image\n");
        let up = machine.run(&["up"]).await;
        assert_eq!(up.code, 1);
        assert!(
            up.err.ends_with("Error: The updater's unfinished update couldn't be set aside, so nothing was changed.\nDocker said: no such image\n"),
            "{}",
            up.err
        );
        let down = machine.run(&["down"]).await;
        assert_eq!(down.code, 0, "{}", down.err);
    }

    #[tokio::test]
    async fn a_stopped_install_starts_without_the_update_its_updater_was_in() {
        let machine = install("stopped").await;
        assert_eq!(machine.run(&["down"]).await.code, 0);
        machine.set("job.json", &record("1.4.0", "running", "switching"));
        machine.set("volumes", "kaeso-local_updater\n");
        machine.forget_calls();
        let ran = machine.run(&["up"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert!(set_aside(&machine));
        let calls = machine.calls();
        assert!(position(&calls, FORGET) < position(&calls, FIRST));
        assert!(!calls.iter().any(|c| c.starts_with("stop ")));

        // One that had written its compose.yaml and nothing else gives way to the update asked for.
        assert_eq!(machine.run(&["down"]).await.code, 0);
        let mut job: Value =
            serde_json::from_str(&record("1.5.0", "running", "downloading")).unwrap();
        job["applying"] = json!("written");
        machine.set("job.json", &serde_json::to_string_pretty(&job).unwrap());
        machine.set("compose.yaml.previous", &compose("1.3.0"));
        std::fs::write(
            machine.install("local").join("compose.yaml"),
            compose("1.5.0"),
        )
        .unwrap();
        let ran = machine.run(&["update", "--json"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert_eq!(ran.json()["from"], "1.3.0");
        assert_eq!(machine.file("local", "compose.yaml"), compose("1.4.0"));
    }

    #[tokio::test]
    async fn the_updater_runs_again_after_a_command_that_failed() {
        let machine = install("put-back").await;
        machine.set("pull-fails", "no route to host\n");
        let ran = machine.run(&["update"]).await;
        assert_eq!(ran.code, 9, "{}", ran.err);
        changed_only_while_it_stood_still(&machine, "compose pull");
        assert_eq!(updater(&machine), "running");
        assert_eq!(machine.file("local", "compose.yaml"), compose("1.3.0"));

        std::fs::remove_file(machine.fake.join("pull-fails")).unwrap();
        machine.set("up-fails", "container kaeso-local-gateway-1 is unhealthy\n");
        assert_eq!(machine.run(&["update"]).await.code, 1);
        assert_eq!(updater(&machine), "running");

        machine.set("down-fails", "Cannot connect to the Docker daemon\n");
        machine.forget_calls();
        for args in [&["down"][..], &["local", "remove", "--yes"]] {
            assert_eq!(machine.run(args).await.code, 1);
            assert_eq!(updater(&machine), "running");
        }
        changed_only_while_it_stood_still(&machine, "compose down");
        changed_only_while_it_stood_still(&machine, "compose --profile * down");
    }

    #[tokio::test]
    async fn compose_yaml_keeps_what_lets_the_updater_write_it() {
        use std::os::unix::fs::MetadataExt;

        let machine = install("in-place").await;
        let file = machine.install("local").join("compose.yaml");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o664)).unwrap();
        let before = std::fs::metadata(&file).unwrap().ino();
        machine.set("pull-fails", "no route to host\n");
        assert_eq!(machine.run(&["update"]).await.code, 9);
        std::fs::remove_file(machine.fake.join("pull-fails")).unwrap();
        assert_eq!(machine.run(&["update"]).await.code, 0);
        assert_eq!(machine.file("local", "compose.yaml"), compose("1.4.0"));
        assert_eq!(
            (std::fs::metadata(&file).unwrap().ino(), mode(&file)),
            (before, 0o664)
        );

        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o444)).unwrap();
        let ran = machine
            .run(&["update", "--version", "2.0.0", "--yes"])
            .await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert_eq!(machine.file("local", "compose.yaml"), compose("2.0.0"));
    }

    #[tokio::test]
    async fn the_updater_runs_again_after_ctrl_c_and_when_the_command_is_ended() {
        let machine = install("stop").await;
        machine.set("at-up", "touch \"$state/upping\"; exec sleep 60\n");
        let signalled = async |args: &[&str], reached: &str, signal: &str| {
            let _ = std::fs::remove_file(machine.fake.join(reached));
            let child = machine.command(args).spawn().unwrap();
            for _ in 0..400 {
                if there(&machine, reached) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            assert!(there(&machine, reached), "never reached: {reached}");
            let sent = std::process::Command::new("kill")
                .args([signal, &child.id().unwrap().to_string()])
                .status();
            assert!(sent.unwrap().success());
            Ran::of(child.wait_with_output().await.unwrap())
        };
        for signal in ["-INT", "-TERM", "-HUP"] {
            let ran = signalled(&["restart", "caddy"], "upping", signal).await;
            assert_eq!(ran.code, 11, "{signal}: {}", ran.err);
            assert!(
                ran.err.ends_with("Error: Stopped.\nKaeso \"local\" may be only partly up; `kaeso up local` starts what is missing.\n"),
                "{}",
                ran.err
            );
            assert_eq!(updater(&machine), "running", "{signal}");
        }
        // A terminal that closes sends every program in it two of them.
        let _ = std::fs::remove_file(machine.fake.join("upping"));
        machine.set("at-start", "sleep 1; touch \"$state/started\"\n");
        let mut closing = machine.command(&["restart", "caddy"]);
        let child = closing.process_group(0).spawn().unwrap();
        while !there(&machine, "upping") {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        for _ in 0..2 {
            let sent = std::process::Command::new("sh")
                .args(["-c", &format!("kill -HUP -{}", child.id().unwrap())])
                .status();
            assert!(sent.unwrap().success());
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        let ran = Ran::of(child.wait_with_output().await.unwrap());
        assert_eq!(ran.code, 11, "{}", ran.err);
        assert!(there(&machine, "started"));
        assert_eq!(updater(&machine), "running");
        std::fs::remove_file(machine.fake.join("at-start")).unwrap();
        assert!(machine.calls().contains(&"start updater1".to_owned()));

        machine.set("job.json", &record("1.4.0", "running", "migrating"));
        machine.set("at-cp", "touch \"$state/waiting\"\n");
        for signal in ["-INT", "-TERM", "-HUP"] {
            let ran = signalled(&["down"], "waiting", signal).await;
            assert_eq!(ran.code, 11, "{signal}: {}", ran.err);
            assert!(ran.err.ends_with("Error: Stopped.\n"), "{}", ran.err);
        }
    }

    #[tokio::test]
    async fn a_command_under_nohup_goes_on_when_the_terminal_closes() {
        let machine = install("nohup").await;
        machine.set("at-up", "touch \"$state/upping\"; sleep 1\n");
        let mut command = Command::new("sh");
        command
            .args([
                "-c",
                "trap '' HUP; exec \"$0\" up",
                env!("CARGO_BIN_EXE_kaeso"),
            ])
            .env("KAESO_CONFIG_DIR", &machine.config)
            .env("KAESO_LANG", "en")
            .env("FAKE_DOCKER", &machine.fake)
            .env("PATH", format!("{}:/usr/bin:/bin", machine.fake.display()))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let child = command.spawn().unwrap();
        for _ in 0..400 {
            if there(&machine, "upping") {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        let sent = std::process::Command::new("kill")
            .args(["-HUP", &child.id().unwrap().to_string()])
            .status();
        assert!(sent.unwrap().success());
        let ran = Ran::of(child.wait_with_output().await.unwrap());
        assert_eq!(ran.code, 0, "{}", ran.err);
    }

    #[tokio::test]
    async fn nothing_changes_while_docker_cannot_say_what_the_updater_does() {
        let machine = install("unknown").await;
        machine.set("cp-fails", "Error response from daemon: i/o timeout\n");
        let ran = machine.run(&["down"]).await;
        assert_eq!(ran.code, 1);
        assert_eq!(
            ran.err,
            "Error: Docker couldn't say whether the updater is installing a release, so nothing was changed.\nDocker said: Error response from daemon: i/o timeout\n"
        );
        std::fs::remove_file(machine.fake.join("cp-fails")).unwrap();
        machine.set("job.json", &record("1.3.0", "succeeded", "online"));
        machine.set("ps-fails", "Error response from daemon: i/o timeout\n");
        assert_eq!(machine.run(&["down"]).await.err, ran.err);
        assert!(!machine.calls().iter().any(|c| c == "compose down"));
        assert_eq!(updater(&machine), "running");
    }

    #[tokio::test]
    async fn an_updater_that_was_turned_off_in_env_stays_as_it_was() {
        let machine = install("profile-off").await;
        std::fs::remove_file(machine.fake.join("updates-itself")).unwrap();
        let ran = machine.run(&["up"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert!(machine.calls().iter().any(|c| c == FIRST));
        changed_only_while_it_stood_still(&machine, FIRST);
        assert_eq!(updater(&machine), "running");
    }
}

mod after_an_update_that_broke_off {
    use super::*;

    const LEFT: &str = "console\tcreated\tCreated\tkaeso-console:1.4.0\tmore1\t499506a0bbcd_kaeso-local-console-1\t\nconsole\trunning\tUp 1 minute (healthy)\tkaeso-console:1.4.0\tmore2\tkaeso-local-console-1\t\nconsole\texited\tExited (0) 1 minute ago\tkaeso-console:1.3.0\tmore3\tkaeso-local-console-1-previous\t\n";
    const PROXY: &str = "docker-filter\trunning\tUp 1 minute (healthy)\tkaeso-updater:1.4.0\tmore4\tkaeso-local-docker-filter-1\t\ndocker-proxy\trunning\tUp 1 minute (unhealthy)\tsocket-proxy:1\tmore5\tkaeso-local-docker-proxy-1\t\n";

    // What the containers looked like after the updater and Compose had both switched them.
    async fn half_switched(name: &str) -> Machine {
        let machine = Machine::new(name).await;
        machine.set("updates-itself", "");
        let port = free_port().to_string();
        let ran = machine.run(&["up", "--port", &port]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        machine.set("more", &format!("{LEFT}{PROXY}"));
        machine.set("no-caddy", "");
        machine.forget_calls();
        machine
    }

    #[tokio::test]
    async fn status_names_each_service_once_and_fails() {
        let machine = half_switched("half-status").await;
        let ran = machine.run(&["status", "--json"]).await;
        assert_eq!(ran.code, 10);
        let status = ran.json();
        assert_eq!(status["state"], "degraded");
        let states: Vec<String> = status["services"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                format!(
                    "{} {}",
                    s["name"].as_str().unwrap(),
                    s["state"].as_str().unwrap()
                )
            })
            .collect();
        assert_eq!(
            states,
            [
                "caddy missing",
                "caddy-init exited",
                "console running",
                "docker-filter running",
                "docker-proxy running",
                "gateway running",
                "postgres running",
                "updater running",
            ]
        );
        let left = [
            "499506a0bbcd_kaeso-local-console-1",
            "kaeso-local-console-1-previous",
        ];
        assert_eq!(status["left_over"], json!(left));
        assert_eq!(ran.error()["code"], "instance_error");
        assert_eq!(
            ran.error()["message"],
            "Kaeso \"local\" isn't healthy: caddy, docker-proxy."
        );

        let text = machine.run(&["status"]).await;
        assert_eq!(text.code, 10);
        assert!(
            text.out.contains("caddy          missing\n"),
            "{}",
            text.out
        );
        assert!(text.out.ends_with(&format!(
            "An update that broke off left containers behind: {}. `kaeso up local` removes them.\n",
            left.join(", ")
        )));
        let listed = machine.run(&["local", "list", "--json"]).await.json();
        assert_eq!(listed["installs"][0]["state"], "degraded");

        // The same containers in the middle of an update.
        machine.set(
            "job.json",
            r#"{ "job": { "id": "upd_1", "to": "1.5.0", "state": "running", "step": "switching" } }"#,
        );
        let updating = machine.run(&["status"]).await;
        assert!(
            updating
                .out
                .ends_with("\nThe updater is installing Kaeso 1.5.0 right now.\n"),
            "{}",
            updating.out
        );
        let updating = machine.run(&["status", "--json"]).await.json();
        assert_eq!(updating["installing"], "1.5.0");
        assert_eq!(updating["left_over"], json!([]));
    }

    #[tokio::test]
    async fn up_removes_what_was_left_and_restarts_a_proxy_that_lost_its_filter() {
        let machine = half_switched("half-up").await;
        let ran = machine.run(&["up"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert!(
            ran.err.contains(
                "Removing the containers an update that broke off left behind: 499506a0bbcd_kaeso-local-console-1, kaeso-local-console-1-previous…\n"
            ),
            "{}",
            ran.err
        );
        let calls = machine.calls();
        for call in ["rm more1", "rm more3", "stop more5"] {
            assert!(calls.contains(&call.to_owned()), "{call}: {calls:#?}");
        }
        for kept in ["more2", "more4"] {
            assert!(!calls.iter().any(|c| c.ends_with(kept)), "{calls:#?}");
        }
        assert!(
            !calls
                .iter()
                .any(|c| c.contains("volume rm") || c.contains("--volumes"))
        );
        let first = calls.iter().position(|c| c.starts_with("compose up"));
        let removed = calls.iter().position(|c| c == "rm more1");
        assert!(removed < first);
        machine.set("more", &format!("{LEFT}{PROXY}"));
        machine.forget_calls();
        assert_eq!(machine.run(&["restart"]).await.code, 0);
        let calls = machine.calls();
        let restarted = calls.iter().position(|c| c.starts_with("compose restart"));
        assert!(calls.iter().position(|c| c == "rm more1") < restarted);

        // The only container of its service may hold data, so it gets its name back.
        machine.set(
            "more",
            "backup\trunning\tUp 1 minute\tbackup:1\tmore6\t0a1b2c3d4e5f_kaeso-local-backup-1\t\n",
        );
        machine.forget_calls();
        let ran = machine.run(&["up"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert!(ran.err.contains("Renamed the container 0a1b2c3d4e5f_kaeso-local-backup-1 to kaeso-local-backup-1, which an update that broke off didn't get to.\n"), "{}", ran.err);
        let calls = machine.calls();
        assert!(calls.contains(&"rename more6 kaeso-local-backup-1".to_owned()));
        assert!(!calls.iter().any(|c| c == "stop more6" || c == "rm more6"));
        machine.set("more", "");
        assert_eq!(machine.run(&["status"]).await.code, 0);
    }

    #[tokio::test]
    async fn update_repairs_an_install_that_is_on_the_release_already() {
        let machine = half_switched("half-update").await;
        let ran = machine.run(&["update"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert!(
            ran.err.contains(
                "Kaeso \"local\" is on 1.4.0 already, but not all of it runs and answers; starting it…\n"
            ),
            "{}",
            ran.err
        );
        assert!(
            ran.out
                .starts_with("✓ Kaeso \"local\" is on 1.4.0 and runs at ")
        );
        assert!(machine.calls().contains(&"rm more1".to_owned()));
    }

    #[tokio::test]
    async fn a_container_that_cannot_be_removed_is_named() {
        let machine = half_switched("half-stuck").await;
        machine.set(
            "rm-fails",
            "Error response from daemon: device or resource busy\n",
        );
        let ran = machine.run(&["up"]).await;
        assert_eq!(ran.code, 1);
        assert!(
            ran.err.ends_with("Error: The container 499506a0bbcd_kaeso-local-console-1, which an update left behind, couldn't be cleared away.\nDocker said: Error response from daemon: device or resource busy\n"),
            "{}",
            ran.err
        );
    }
}

// 1.4.0 changed the database, which a gateway of 1.3.0 then refuses.
mod after_an_update_that_migrated {
    use super::*;

    const MIGRATED: &str = "20260201000000";

    fn record(state: &str, step: &str) -> String {
        json!({
            "job": {
                "id": "upd_1", "from": "1.3.0", "to": "1.4.0", "state": state, "step": step,
                "reason": null, "finished_at": null,
            },
            "switched": [], "migrates": true,
        })
        .to_string()
    }

    // compose.yaml names 1.3.0, and the updater's gateway of 1.4.0 has run.
    async fn gone_on(name: &str, gateway: &str) -> Machine {
        let machine = Machine::new(name).await;
        machine.set("updates-itself", "");
        let port = free_port().to_string();
        let ran = machine
            .run(&["up", "--port", &port, "--version", "1.3.0"])
            .await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        machine.set("by-updater", gateway);
        machine.set("running-kaeso-local", "1.4.0\n");
        machine.set("migrated", MIGRATED);
        machine.set("job.json", &record("rollback_failed", "migrating"));
        machine.forget_calls();
        machine
    }

    fn started_1_3_0(machine: &Machine) -> bool {
        machine.fake.join("unhealthy").exists()
    }

    const HEALTHY: &str = "running\tUp 2 minutes (healthy)";
    const EXITED: &str = "exited\tExited (0) 1 minute ago";
    const ON: &str = "Kaeso \"local\" went on to 1.4.0 already, and 1.3.0 can't take over its data any more, so it goes on with 1.4.0.\n";

    #[tokio::test]
    async fn up_and_restart_go_on_with_the_release_that_runs() {
        for (name, args) in [("on-up", "up"), ("on-restart", "restart")] {
            let machine = gone_on(name, HEALTHY).await;
            let ran = machine.run(&[args]).await;
            assert_eq!(ran.code, 0, "{}", ran.err);
            assert!(ran.err.contains(ON), "{}", ran.err);
            assert!(
                ran.err
                    .contains("Updating Kaeso \"local\" from 1.3.0 to 1.4.0…\n"),
                "{}",
                ran.err
            );
            assert!(!started_1_3_0(&machine));
            assert_eq!(machine.file("local", "compose.yaml"), compose("1.4.0"));
            assert_eq!(
                machine.file("local", "compose.yaml.previous"),
                compose("1.3.0")
            );
        }
    }

    // compose.yaml names 1.3.0 again, and the gateway of `runs` still does, whose update ended
    // well.
    async fn put_back(name: &str, runs: &str) -> Machine {
        let machine = gone_on(name, HEALTHY).await;
        std::fs::remove_file(machine.fake.join("migrated")).unwrap();
        machine.set("running-kaeso-local", &format!("{runs}\n"));
        machine.set(
            "job.json",
            &record("succeeded", "online").replace("1.4.0", runs),
        );
        machine
    }

    #[tokio::test]
    async fn an_older_compose_yaml_is_started_when_no_migration_lies_between() {
        for args in [&["up"][..], &["restart"]] {
            let machine = put_back(&format!("back-{}", args[0]), "1.3.1").await;
            let ran = machine.run(args).await;
            assert_eq!(ran.code, 0, "{}", ran.err);
            assert!(!ran.err.contains("can't take over its data"), "{}", ran.err);
            assert!(
                ran.err.contains("Kaeso \"local\" runs 1.3.1, but its compose.yaml names 1.3.0. Its data still fits 1.3.0, so it goes back to 1.3.0. To return to 1.3.1, run `kaeso update -i local --version 1.3.1`.\n"),
                "{}",
                ran.err
            );
            assert_eq!(machine.file("local", "compose.yaml"), compose("1.3.0"));
            assert_eq!(
                std::fs::read_to_string(machine.fake.join("running-kaeso-local")).unwrap(),
                "1.3.0\n"
            );
        }
    }

    #[tokio::test]
    async fn an_older_compose_yaml_never_starts_on_a_migrated_database() {
        let machine = put_back("back-postgres", "1.4.0").await;
        machine.set("migrated", MIGRATED);
        let ran = machine.run(&["up"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert!(ran.err.contains(ON), "{}", ran.err);
        assert!(!started_1_3_0(&machine));
        assert_eq!(machine.file("local", "compose.yaml"), compose("1.4.0"));

        let machine = put_back("back-clickhouse", "1.3.5").await;
        machine.set("clickhouse", "2\n");
        let ran = machine.run(&["up"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert!(
            ran.err.contains(&ON.replace("1.4.0", "1.3.5")),
            "{}",
            ran.err
        );
        assert_eq!(machine.file("local", "compose.yaml"), compose("1.3.5"));
    }

    #[tokio::test]
    async fn going_on_says_only_what_is_known() {
        let unsure = |runs: &str| {
            format!(
                "Kaeso \"local\" runs {runs}, but its compose.yaml names 1.3.0. It isn't certain that 1.3.0 can still use its data, so it goes on with {runs}.\n"
            )
        };
        let machine = put_back("unsure-database", "1.3.1").await;
        machine.set("no-database", "");
        let ran = machine.run(&["up"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert!(ran.err.contains(&unsure("1.3.1")), "{}", ran.err);
        assert_eq!(machine.file("local", "compose.yaml"), compose("1.3.1"));

        // It may be migrating right now, ClickHouse also once it is healthy.
        for (name, gateway, runs) in [
            (
                "unsure-starting",
                "running\tUp 3 seconds (health: starting)",
                "1.4.0",
            ),
            ("unsure-clickhouse", HEALTHY, "1.3.5"),
        ] {
            let machine = put_back(name, runs).await;
            machine.set("by-updater", gateway);
            let ran = machine.run(&["up"]).await;
            assert_eq!(ran.code, 0, "{}", ran.err);
            assert!(ran.err.contains(&unsure(runs)), "{}", ran.err);
            assert_eq!(machine.file("local", "compose.yaml"), compose(runs));
        }
    }

    #[tokio::test]
    async fn an_update_that_never_wrote_compose_yaml_is_no_way_back() {
        let unwritten = record("succeeded", "online")
            .replace("\"reason\":null", "\"reason\":\"compose_unwritable\"");
        for (name, job) in [
            ("unwritten", unwritten),
            ("broke-off", record("rollback_failed", "online")),
        ] {
            let machine = put_back(name, "1.3.1").await;
            machine.set("job.json", &job.replace("1.4.0", "1.3.1"));
            let ran = machine.run(&["up"]).await;
            assert_eq!(ran.code, 0, "{}", ran.err);
            assert!(
                ran.err.contains("The update of Kaeso \"local\" to 1.3.1 didn't get into its compose.yaml, which still names 1.3.0, so it goes on with 1.3.1.\n"),
                "{}",
                ran.err
            );
            assert_eq!(machine.file("local", "compose.yaml"), compose("1.3.1"));
        }
    }

    #[tokio::test]
    async fn up_asks_the_database_when_no_gateway_runs() {
        let machine = gone_on("on-asked", EXITED).await;
        let ran = machine.run(&["up"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert!(ran.err.contains(ON), "{}", ran.err);
        assert_eq!(machine.file("local", "compose.yaml"), compose("1.4.0"));

        // The record alone, after `kaeso down`.
        let machine = gone_on("on-record", HEALTHY).await;
        assert_eq!(machine.run(&["down"]).await.code, 0);
        std::fs::remove_file(machine.fake.join("by-updater")).unwrap();
        machine.set("volumes", "kaeso-local_updater\n");
        let ran = machine.run(&["up"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert!(ran.err.contains(ON), "{}", ran.err);

        // A release that changed only ClickHouse.
        let machine = gone_on("on-clickhouse", EXITED).await;
        std::fs::remove_file(machine.fake.join("migrated")).unwrap();
        machine.set("clickhouse", "2\n");
        machine.set("running-kaeso-local", "1.3.5\n");
        machine.set(
            "job.json",
            &record("rollback_failed", "migrating").replace("1.4.0", "1.3.5"),
        );
        let ran = machine.run(&["up"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert_eq!(machine.file("local", "compose.yaml"), compose("1.3.5"));

        // A backup of PostgreSQL alone was put back: 1.3.0 runs there, without request logs.
        let machine = gone_on("on-half-backup", EXITED).await;
        std::fs::remove_file(machine.fake.join("migrated")).unwrap();
        machine.set("clickhouse", "2\n");
        let ran = machine.run(&["up"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert_eq!(machine.file("local", "compose.yaml"), compose("1.3.0"));

        // An update that ended well wrote compose.yaml, so a person put the older one back. That
        // needs no network.
        let machine = gone_on("on-downgrade", HEALTHY).await;
        assert_eq!(machine.run(&["down"]).await.code, 0);
        for gone in ["by-updater", "migrated"] {
            std::fs::remove_file(machine.fake.join(gone)).unwrap();
        }
        machine.set("volumes", "kaeso-local_updater\n");
        machine.set("job.json", &record("succeeded", "online"));
        let mut command = machine.command(&["up"]);
        command.env("KAESO_RELEASES_URL", "http://127.0.0.1:1");
        let ran = Ran::of(command.output().await.unwrap());
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert_eq!(machine.file("local", "compose.yaml"), compose("1.3.0"));

        // Somebody put the backup back and went back on purpose.
        let machine = gone_on("on-backup", EXITED).await;
        std::fs::remove_file(machine.fake.join("migrated")).unwrap();
        let ran = machine.run(&["up"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert_eq!(ran.err, "Starting Kaeso \"local\"…\n");
        assert_eq!(machine.file("local", "compose.yaml"), compose("1.3.0"));
    }

    // `docker compose up -d` typed during the update started 1.3.0 again, so its record ended at an
    // early step.
    #[tokio::test]
    async fn up_believes_a_gateway_that_says_its_data_is_newer() {
        let machine = gone_on("says-newer", EXITED).await;
        machine.set("running-kaeso-local", "1.3.0\n");
        machine.set("job.json", &record("rollback_failed", "switching"));
        let ran = machine.run(&["up"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert!(ran.err.contains(ON), "{}", ran.err);
        assert!(!started_1_3_0(&machine));
        assert_eq!(machine.file("local", "compose.yaml"), compose("1.4.0"));
    }

    #[tokio::test]
    async fn up_starts_nothing_while_it_cannot_tell() {
        let machine = gone_on("untold", EXITED).await;
        machine.set("no-database", "");
        let ran = machine.run(&["up"]).await;
        assert_eq!(ran.code, 1);
        assert!(
            ran.err
                .contains("`kaeso update -i local` brings it to the newest one."),
            "{}",
            ran.err
        );
        assert!(!started_1_3_0(&machine));

        let machine = gone_on("offline", HEALTHY).await;
        let mut command = machine.command(&["up"]);
        command.env("KAESO_RELEASES_URL", "http://127.0.0.1:1");
        let ran = Ran::of(command.output().await.unwrap());
        assert_eq!(ran.code, 9, "{}", ran.err);
        assert!(ran.err.contains("`kaeso update -i local`"), "{}", ran.err);
        assert!(!started_1_3_0(&machine));
        assert_eq!(machine.file("local", "compose.yaml"), compose("1.3.0"));
    }

    #[tokio::test]
    async fn a_run_that_failed_leaves_the_hint_for_the_next_one() {
        let machine = gone_on("hint", HEALTHY).await;
        assert_eq!(machine.run(&["down"]).await.code, 0);
        std::fs::remove_file(machine.fake.join("by-updater")).unwrap();
        machine.set("volumes", "kaeso-local_updater\n");
        let running: Value = serde_json::from_str(&record("running", "migrating")).unwrap();
        machine.set("job.json", &serde_json::to_string_pretty(&running).unwrap());
        let mut command = machine.command(&["up"]);
        command.env("KAESO_RELEASES_URL", "http://127.0.0.1:1");
        assert_eq!(command.output().await.unwrap().status.code(), Some(9));
        let kept = std::fs::read_to_string(machine.fake.join("job.json")).unwrap();
        let kept: Value = serde_json::from_str(&kept).unwrap();
        assert_eq!(
            kept["job"]["state"], "failed",
            "the updater leaves it alone"
        );
        assert_eq!(kept["job"]["reason"], "interrupted");

        // Once the databases said that it changed nothing, no start asks again.
        let marked = std::fs::read_to_string(machine.fake.join("job.json")).unwrap();
        machine.set("job.json", &serde_json::to_string_pretty(&running).unwrap());
        std::fs::remove_file(machine.fake.join("migrated")).unwrap();
        assert_eq!(machine.run(&["up"]).await.code, 0);
        assert_eq!(machine.run(&["down"]).await.code, 0);
        let mut command = machine.command(&["up"]);
        command.env("KAESO_RELEASES_URL", "http://127.0.0.1:1");
        let ran = Ran::of(command.output().await.unwrap());
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert_eq!(machine.run(&["down"]).await.code, 0);
        machine.set("job.json", &marked);
        machine.set("migrated", MIGRATED);

        machine.set("refuses", "");
        let ran = machine.run(&["up"]).await;
        assert!(
            ran.err.contains("Error: Kaeso 1.4.0 refused this install's settings, so nothing of \"local\" was started or changed.\n"),
            "{}",
            ran.err
        );
        std::fs::remove_file(machine.fake.join("refuses")).unwrap();
        let ran = machine.run(&["update", "--version", "1.3.5"]).await;
        assert_eq!(ran.code, 7, "{}", ran.err);
        let ran = machine.run(&["up"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert!(ran.err.contains(ON), "{}", ran.err);
        assert!(!started_1_3_0(&machine));
    }

    #[tokio::test]
    async fn a_gateway_that_refuses_newer_data_points_to_update() {
        let machine = gone_on("refused", EXITED).await;
        std::fs::remove_file(machine.fake.join("by-updater")).unwrap();
        std::fs::remove_file(machine.fake.join("job.json")).unwrap();
        machine.set("no-gateway", "");
        let ran = machine.run(&["up"]).await;
        assert_eq!(ran.code, 1);
        assert!(
            ran.err.contains("A newer release changed its database already, and an older one can't run on it. `kaeso update -i local` brings it to the newest release.\n"),
            "{}",
            ran.err
        );
        assert!(!ran.err.contains("fix the cause"), "{}", ran.err);
        std::fs::remove_file(machine.fake.join("unhealthy")).unwrap();
        let ran = machine.run(&["update"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
    }

    #[tokio::test]
    async fn update_never_goes_back_behind_the_gateway_that_runs() {
        let machine = gone_on("never-back", HEALTHY).await;
        let ran = machine.run(&["update", "--version", "1.3.0"]).await;
        assert_eq!(ran.code, 7, "{}", ran.err);
        assert!(!started_1_3_0(&machine));
        machine.set("by-updater", EXITED);
        let ran = machine.run(&["update", "--version", "1.3.0"]).await;
        assert_eq!(ran.code, 7, "{}", ran.err);
        assert!(!started_1_3_0(&machine));
        assert!(!ran.err.contains("already"), "{}", ran.err);
        assert!(
            ran.err.contains("`kaeso up local` starts it on 1.4.0.\n"),
            "{}",
            ran.err
        );
        machine.set("by-updater", HEALTHY);
        machine.set("refuses", "");
        let ran = machine.run(&["update"]).await;
        assert!(
            ran.err
                .contains("so nothing of \"local\" was started or changed.\n"),
            "{}",
            ran.err
        );
        std::fs::remove_file(machine.fake.join("refuses")).unwrap();
        let ran = machine.run(&["update", "--json"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert_eq!(ran.json()["from"], "1.3.0");
    }

    #[tokio::test]
    async fn update_ends_well_only_when_a_gateway_runs() {
        let machine = gone_on("no-gateway", HEALTHY).await;
        std::fs::remove_file(machine.fake.join("by-updater")).unwrap();
        machine.set("no-gateway", "");
        machine.set("updater", "exited");
        machine.set("job.json", &record("running", "switching"));
        machine.set("over", &record("rollback_failed", "switching"));
        machine.set(
            "at-start",
            "[ ! -f \"$state/over\" ] || mv \"$state/over\" \"$state/job.json\"\n",
        );
        std::fs::write(
            machine.install("local").join("compose.yaml"),
            compose("1.4.0"),
        )
        .unwrap();
        let ran = machine.run(&["update"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert!(
            ran.err
                .contains("The updater's update to Kaeso 1.4.0 didn't end well;"),
            "{}",
            ran.err
        );
        assert!(
            ran.err.contains(
                "is on 1.4.0 already, but not all of it runs and answers; starting it…\n"
            ),
            "{}",
            ran.err
        );
        assert!(!machine.fake.join("no-gateway").exists(), "it started one");
        assert!(
            ran.out
                .starts_with("✓ Kaeso \"local\" is on 1.4.0 and runs at ")
        );

        assert_eq!(machine.run(&["down"]).await.code, 0);
        let ran = machine.run(&["update"]).await;
        assert_eq!(ran.code, 0, "{}", ran.err);
        assert_eq!(
            ran.out,
            "Kaeso \"local\" is on 1.4.0 already.\nIt is stopped; start it with `kaeso up local`.\n"
        );
    }

    #[tokio::test]
    async fn an_address_of_your_own_is_asked_there_or_not_at_all() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};

        let machine = gone_on("own-address", HEALTHY).await;
        // macOS has no second loopback address, so it is another port.
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let own = listener.local_addr().unwrap();
        let asked = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&asked);
        let app = Router::new().route(
            "/platform/v1/auth/methods",
            get(move || async move {
                count.fetch_add(1, Ordering::SeqCst);
                "{}"
            }),
        );
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        for (port, times) in [
            (format!("{own}\n"), 1),
            ("0.0.0.0:0\n".to_owned(), 0),
            (String::new(), 0),
        ] {
            machine.set("port", &port);
            // The install's own port says 503, so asking there would fail.
            machine.set("at-up", "touch \"$state/flag\"\n");
            let ran = machine.run(&["up"]).await;
            assert_eq!(ran.code, 0, "{port}: {}", ran.err);
            assert_eq!(asked.swap(0, Ordering::SeqCst), times, "{port}");
        }
    }

    #[tokio::test]
    async fn the_flag_of_an_update_that_ended_goes() {
        let machine = gone_on("flag", HEALTHY).await;
        for args in [&["update"][..], &["update"], &["up"], &["restart"]] {
            machine.set("flag", "");
            let ran = machine.run(args).await;
            assert_eq!(ran.code, 0, "{args:?}: {}", ran.err);
            assert!(!machine.fake.join("flag").exists(), "{args:?}");
        }
    }
}
