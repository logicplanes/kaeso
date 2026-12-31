import json
import os
import re
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
PASSWORD = "c0ffee0ddba11"


def config(env: dict[str, str] | None = None) -> dict:
    base = {k: v for k, v in os.environ.items() if not k.startswith("COMPOSE_") and k != "KAESO_DIR"}
    passwords = ("POSTGRES_PASSWORD", "POSTGRES_SUPERUSER_PASSWORD", "CLICKHOUSE_PASSWORD", "VALKEY_PASSWORD")
    base |= {name: PASSWORD for name in passwords} | (env or {})
    out = subprocess.run(
        ["docker", "compose", "-f", "deploy/compose.yaml", "--env-file", "deploy/.env.example", "--profile=updater"]
        + ["config", "--format", "json"],
        cwd=ROOT,
        env=base,
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    return json.loads(out)


@pytest.fixture(scope="module")
def services() -> dict:
    return config()["services"]


HEX = "0123456789abcdef" * 4
ID = HEX
DIGEST = f"sha256:{HEX}"
KAESO = [f"ghcr.io/logicplanes/kaeso-{name}@{DIGEST}" for name in ("gateway", "console", "updater")]
PINNED = [*KAESO, f"postgres:18.6-alpine@{DIGEST}", f"ghcr.io/logicplanes/kaeso-console:1.4.2@{DIGEST}", f"clickhouse/clickhouse-server:26.3.62.3-alpine@{DIGEST}"]
UPDATER_CALLS = {
    "HEAD": ["/_ping"],
    "GET": [
        *(f"/v{version}/version" for version in ("1.44", "1.54")),
        "/v1.44/containers/json",
        f"/v1.44/containers/{ID[:12]}/json",
        f"/v1.54/containers/{ID}/json",
        f"/v1.44/containers/{ID}/logs",
        f"/v1.44/images/{DIGEST}/json",
        *(f"/v1.54/images/{image}/json" for image in PINNED),
        "/v1.54/networks",
        "/v1.54/networks/kaeso_docker",
        "/v1.54/volumes",
        "/v1.54/volumes/kaeso_postgres",
    ],
    "POST": [
        "/v1.44/images/create",
        *(f"/v1.44/images/{image}/tag" for image in KAESO),
        "/v1.54/containers/create",
        *(f"/v1.54/containers/{ID}/{action}" for action in ("start", "stop", "rename")),
        "/v1.54/networks/create",
        "/v1.54/volumes/create",
    ],
    "PUT": [f"/v1.54/containers/{ID}/archive"],
    "DELETE": [f"/v1.44/containers/{ID}"],
}
NEVER = {
    "GET": [
        "/version",
        "/v1.43/version",
        "/v2.0/version",
        "/v1.44/info",
        "/v1.44/images/json",
        "/v1.44/containers/kaeso-postgres-1/json",
        f"/v1.44/containers/{ID[:20]}/json",
        f"/v1.44/containers/{ID[:12]}/logs",
        f"/v1.44/containers/{ID}/archive",
        f"/v1.44/containers/{ID}/export",
        "/v1.44/images/postgres:18.6-alpine/json",
        f"/v1.44/images/{DIGEST}/get",
        "/v1.44/volumes/kaeso_postgres/../../info",
        "/v1.44/secrets",
        "/v1.44/events",
    ],
    "POST": [
        "/v1.44/build",
        "/v1.44/images/load",
        f"/v1.44/images/{DIGEST}/tag",
        "/v1.44/images/alpine/tag",
        f"/v1.44/images/{DIGEST}/push",
        f"/v1.44/containers/{ID}/exec",
        f"/v1.44/exec/{ID}/start",
        f"/v1.44/containers/{ID}/attach",
        f"/v1.44/containers/{ID}/update",
        f"/v1.44/containers/{ID}/kill",
        f"/v1.44/containers/{ID}/commit",
        "/v1.44/containers/prune",
        "/v1.44/volumes/prune",
        f"/v1.44/networks/{ID}/connect",
        "/v1.44/plugins/pull",
        "/v1.44/swarm/init",
        "/v1.44/services/create",
    ],
    "DELETE": [f"/v1.44/images/{DIGEST}", "/v1.44/volumes/kaeso_postgres", f"/v1.44/networks/{ID}", "/v1.44/containers/kaeso-postgres-1"],
    "PUT": [f"/v1.44/containers/{ID[:12]}/archive", "/v1.44/containers/kaeso-postgres-1/archive", "/v1.44/volumes/kaeso_postgres"],
    "HEAD": [f"/v1.44/containers/{ID}/archive", "/v1.44/_ping"],
}


def proxy_allows(command: list[str]) -> dict[str, list[re.Pattern]]:
    allowed: dict[str, list[re.Pattern]] = {}
    for flag in command:
        found = re.fullmatch(r"-allow([A-Z]+)=(.+)", flag)
        if found:
            allowed.setdefault(found[1], []).append(re.compile(found[2]))
    return allowed


def test_the_docker_proxy_lets_the_updater_and_its_compose_runner_call_only_the_endpoints_they_use():
    allowed = proxy_allows(config()["services"]["docker-proxy"]["command"])
    assert set(allowed) == {"HEAD", "GET", "POST", "PUT", "DELETE"}
    for method, paths in UPDATER_CALLS.items():
        for path in paths:
            assert any(p.fullmatch(path) for p in allowed[method]), f"{method} {path}"
    for method, paths in NEVER.items():
        for path in paths:
            assert not any(p.fullmatch(path) for p in allowed.get(method, [])), f"{method} {path}"


def bind_mounts_from(env: dict[str, str]) -> str:
    command = config(env)["services"]["docker-proxy"]["command"]
    assert "-allowfrom=updater,updater-runner" in command
    return next(flag for flag in command if flag.startswith("-allowbindmountfrom=")).split("=", 1)[1]


def test_the_docker_proxy_allows_bind_mounts_only_from_the_install_folder(tmp_path):
    assert bind_mounts_from({"KAESO_DIR": str(tmp_path), "PWD": "/"}) == str(tmp_path)


def test_the_docker_proxy_refuses_to_start_without_the_install_folder(services, tmp_path):
    unset = bind_mounts_from({"PWD": str(tmp_path)})
    assert bind_mounts_from({"KAESO_DIR": "", "PWD": str(tmp_path)}) == unset
    started = subprocess.run(
        ["docker", "run", "--rm", services["docker-proxy"]["image"], f"-allowbindmountfrom={unset}"],
        capture_output=True,
        text=True,
        timeout=60,
    )
    assert started.returncode != 0
    assert "set KAESO_DIR in .env" in started.stderr + started.stdout


def test_the_docker_proxy_reaches_docker_only_through_the_filter_that_checks_request_bodies(services):
    holders = [name for name, s in services.items() if any(v["target"] == "/var/run/docker.sock" for v in s.get("volumes", []))]
    assert holders == ["docker-filter"]
    proxy, checked = services["docker-proxy"], services["docker-filter"]
    assert "-socketpath=/run/docker-filter/docker.sock" in proxy["command"]
    assert [(v["source"], v["target"], v.get("read_only", False)) for v in proxy["volumes"]] == [("docker_filter", "/run/docker-filter", True)]
    assert proxy["depends_on"]["docker-filter"]["condition"] == "service_healthy"
    assert proxy["depends_on"]["docker-filter"]["restart"] is True, "it starts anew with the filter, so its health does too"
    assert checked["image"] == services["updater"]["image"]
    assert checked["command"] == ["docker-filter"]
    assert checked["network_mode"] == "none"
    assert checked["environment"]["KAESO_DIR"] == ""
    assert checked["environment"]["EDGE_SUBNET"] == "172.30.83.0/24"
    assert {v["target"]: v["source"] for v in checked["volumes"]}["/run/docker-filter"] == "docker_filter"
    assert checked["healthcheck"]["test"] == ["CMD", "/usr/local/bin/kaeso-updater", "docker-filter", "healthcheck"]


def test_the_docker_filter_allows_new_networks_only_the_range_the_edge_network_has():
    for subnet in ("172.30.83.0/24", "10.83.0.0/24"):
        found = config({"EDGE_SUBNET": subnet})
        assert found["networks"]["edge"]["ipam"]["config"] == [{"subnet": subnet}]
        assert found["services"]["docker-filter"]["environment"]["EDGE_SUBNET"] == subnet


def test_no_service_gains_privileges_or_keeps_capabilities_it_does_not_need(services):
    needed = {
        "caddy-init": ["CHOWN", "DAC_OVERRIDE"],
        "caddy": [],
        "gateway": [],
        "console": [],
        "docker-proxy": [],
        "docker-filter": [],
        "updater": [],
        "updater-init": ["CHOWN", "DAC_OVERRIDE", "FOWNER"],
        "postgres": ["CHOWN", "DAC_OVERRIDE", "FOWNER", "SETGID", "SETUID"],
        "clickhouse": ["CHOWN", "DAC_OVERRIDE", "FOWNER", "KILL", "SETGID", "SETUID"],
        "valkey": [],
    }
    for name, service in services.items():
        assert service["security_opt"] == ["no-new-privileges:true"], name
        assert service["cap_drop"] == ["ALL"], name
        if name in needed:
            assert sorted(service.get("cap_add", [])) == needed[name], name


def test_the_edge_and_the_kaeso_images_run_without_root_on_read_only_file_systems(services):
    assert services["caddy"]["user"] == "65532:65532"
    assert services["valkey"]["user"] == "999:1000"
    for name in ("caddy", "gateway", "console", "updater", "docker-proxy", "docker-filter"):
        assert services[name]["read_only"] is True, name
    assert {t.split(":")[0] for t in services["console"]["tmpfs"]} == {"/tmp", "/var/lib/console/data", "/var/lib/console/config"}
    assert services["caddy"]["tmpfs"] == ["/tmp"]
    writable = {v["target"] for v in services["caddy"]["volumes"] if not v.get("read_only")}
    assert writable == {"/data", "/config"}
    assert "configs" not in services["caddy"]
    assert [(c["source"], c["target"]) for c in services["caddy-init"]["configs"]] == [
        ("caddyfile", "/site/Caddyfile"),
        ("updating_page", "/site/updating/index.html"),
    ]
    init = services["caddy-init"]
    assert init["network_mode"] == "none"
    assert init["command"][:2] == ["sh", "-c"]
    assert init["command"][2].rstrip().endswith("exec chown -R 65532:65532 /data /config")
    assert services["caddy"]["depends_on"]["caddy-init"]["condition"] == "service_completed_successfully"


def test_the_edge_runs_the_console_image_and_binds_its_ports_without_capabilities(services):
    for name in ("caddy-init", "caddy", "updater-init"):
        assert services[name]["image"] == services["console"]["image"], name
    assert not [s["image"] for s in services.values() if s["image"].startswith("caddy:")]
    edge = services["caddy"]
    assert edge["sysctls"] == {"net.ipv4.ip_unprivileged_port_start": "0"}
    assert edge["command"] == ["caddy", "run", "--config", "/etc/caddy/Caddyfile", "--adapter", "caddyfile"]
    assert {k: edge["environment"][k] for k in ("XDG_DATA_HOME", "XDG_CONFIG_HOME")} == {"XDG_DATA_HOME": "/data", "XDG_CONFIG_HOME": "/config"}


def test_the_updater_runs_as_the_user_its_files_and_volumes_belong_to(services):
    assert services["updater"]["user"] == "65532:65532"
    init = services["updater-init"]
    assert init["profiles"] == ["updater"]
    assert init["network_mode"] == "none"
    assert init["command"][-1] == (
        "chown -R 65532:65532 /maintenance /state && chgrp 65532 /kaeso/compose.yaml && chmod g=rw,o-w /kaeso/compose.yaml"
    )
    mounts = {v["target"]: v["source"] for v in init["volumes"]}
    assert {t: mounts[t] for t in ("/maintenance", "/state")} == {"/maintenance": "maintenance", "/state": "updater"}
    assert mounts["/kaeso/compose.yaml"].endswith("compose.yaml")
    assert services["updater"]["depends_on"]["updater-init"]["condition"] == "service_completed_successfully"


def test_every_service_has_memory_pids_and_log_limits_that_env_can_raise(services):
    for name, service in services.items():
        assert int(service["mem_limit"]) > 0, name
        assert service["pids_limit"] > 0, name
        assert service["logging"] == {"driver": "json-file", "options": {"max-size": "10m", "max-file": "5"}}, name
    raised = config({"GATEWAY_MEMORY": "6g", "CLICKHOUSE_PIDS": "9000"})["services"]
    assert raised["gateway"]["mem_limit"] == str(6 << 30)
    assert raised["clickhouse"]["pids_limit"] == 9000


def seconds(duration: str) -> int:
    parts = re.fullmatch(r"(?:(\d+)m)?(?:(\d+)s)?", duration)
    assert parts and duration, duration
    return int(parts[1] or 0) * 60 + int(parts[2] or 0)


def test_docker_waits_for_the_gateway_to_drain_before_it_kills_it(services):
    shutdown_grace, outcomes, logs, mail = 30, 10, 10, 10
    assert seconds(services["gateway"]["stop_grace_period"]) > shutdown_grace + outcomes + logs + mail


def test_the_gateway_may_open_a_connection_to_a_provider_for_every_app_connection(services):
    max_connections = waiting = 4096
    nofile = services["gateway"]["ulimits"]["nofile"]
    assert nofile["soft"] == nofile["hard"] >= 2 * max_connections + waiting + 256


def test_caddy_closes_idle_connections_to_the_gateway_before_the_gateway_does():
    caddyfile = config()["configs"]["caddyfile"]["content"]
    proxy = caddyfile.split("(gateway) {\n", 1)[1].split("\n}\n", 1)[0]
    assert caddyfile.count("import gateway") == 2, "the install's domain and the model API's own hostname"
    assert re.search(r"^\t+dynamic a {\n\t+name gateway\n\t+port 8080\n", proxy, re.M), "every gateway replica, by Docker's DNS"
    assert re.search(r"^\t+lb_policy least_conn$", proxy, re.M), proxy
    keepalive = re.search(r"^\t+keepalive (\S+)$", proxy, re.M)
    header_read_timeout = 30
    assert keepalive and seconds(keepalive[1]) < header_read_timeout, proxy
    assert re.search(r"^\t+keepalive_idle_conns_per_host 512$", proxy, re.M), proxy


def test_postgres_sizes_its_memory_from_its_limit():
    postgres = config({"POSTGRES_MEMORY": "8g"})["services"]["postgres"]
    assert postgres["mem_limit"] == str(8 << 30)
    script = postgres["command"][2].replace("$$", "$")
    assert "/sys/fs/cgroup/memory.max" in script
    assert script.splitlines()[-1].startswith("exec docker-entrypoint.sh postgres ")


def test_valkey_reads_its_password_from_a_file_and_never_evicts_counters():
    found = config({"VALKEY_MAXMEMORY": "300mb"})
    valkey = found["services"]["valkey"]
    assert PASSWORD not in json.dumps(valkey["command"])
    assert valkey["command"] == ["valkey-server", "/usr/local/etc/valkey/valkey.conf"]
    assert [c["target"] for c in valkey["configs"]] == ["/usr/local/etc/valkey/valkey.conf"]
    lines = found["configs"]["valkey"]["content"].splitlines()
    assert f'requirepass "{PASSWORD}"' in lines
    assert "maxmemory 300mb" in lines
    assert "maxmemory-policy noeviction" in lines
    assert "appendonly yes" in lines


def test_the_edge_caddy_has_no_admin_endpoint():
    caddyfile = config()["configs"]["caddyfile"]["content"]
    assert caddyfile.startswith("{\n\tadmin off\n}\n")


def test_the_gateway_trusts_forwarded_addresses_only_from_loopback_and_the_edge_network():
    found = config()
    assert found["networks"]["edge"]["ipam"]["config"] == [{"subnet": "172.30.83.0/24"}]
    assert found["services"]["gateway"]["environment"]["KAESO_TRUSTED_PROXIES"] == "127.0.0.0/8,::1/128,172.30.83.0/24"
    moved = config({"EDGE_SUBNET": "10.83.0.0/24"})
    assert moved["networks"]["edge"]["ipam"]["config"] == [{"subnet": "10.83.0.0/24"}]
    assert moved["services"]["gateway"]["environment"]["KAESO_TRUSTED_PROXIES"] == "127.0.0.0/8,::1/128,10.83.0.0/24"
    own = config({"KAESO_TRUSTED_PROXIES": "172.30.84.2"})
    assert own["services"]["gateway"]["environment"]["KAESO_TRUSTED_PROXIES"] == "172.30.84.2"
