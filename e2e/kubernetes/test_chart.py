"""The Helm chart as `helm template` renders it, checked against the Compose install it mirrors."""

import base64
import contextlib
import io
import itertools
import json
import re
import shutil
import subprocess
import tomllib
from pathlib import Path

import pytest
import schemas
import yaml

ROOT = Path(__file__).resolve().parents[2]
CHART = ROOT / "deploy" / "helm" / "kaeso"
VERSION = json.loads((ROOT / "package.json").read_text())["version"]
URL = "https://kaeso.example.com"
STORES = ["--set", "postgres.existingSecret=pg", "--set", "valkey.existingSecret=vk", "--set", "clickhouse.existingSecret=ch"]
SECRETS = {"KAESO_MASTER_KEYS", "KAESO_POSTGRES_URL", "KAESO_CLICKHOUSE_URL", "KAESO_VALKEY_URL", "KAESO_SMTP_PASSWORD"}

pytestmark = pytest.mark.skipif(shutil.which("helm") is None, reason="needs helm")


def helm(*args: str, check: bool = True) -> subprocess.CompletedProcess:
    return subprocess.run(["helm", *args], capture_output=True, text=True, check=check)


def render(*args: str) -> list[dict]:
    out = helm("template", "kaeso", str(CHART), "--namespace", "kaeso", "--set", f"publicUrl={URL}", *args).stdout
    return [d for d in yaml.safe_load_all(out) if d]


def refused(*args: str) -> str:
    r = helm("template", "kaeso", str(CHART), *args, check=False)
    assert r.returncode != 0, r.stdout
    return r.stderr


def one(docs: list[dict], kind: str, name: str) -> dict:
    [found] = [d for d in docs if d["kind"] == kind and d["metadata"]["name"] == name]
    return found


def env_of(container: dict) -> dict[str, dict]:
    return {e["name"]: e for e in container["env"]}


@pytest.fixture(scope="module")
def default() -> list[dict]:
    return render(*STORES)


@pytest.fixture(scope="module")
def bundled() -> list[dict]:
    return render("--set", "bundled.enabled=true")


def test_the_chart_and_its_images_follow_the_release():
    chart = yaml.safe_load((CHART / "Chart.yaml").read_text())
    assert (chart["version"], chart["appVersion"]) == (VERSION, VERSION)


def test_the_bundled_stores_pin_the_images_compose_does():
    compose = yaml.safe_load((ROOT / "deploy" / "compose.yaml").read_text())["services"]
    values = yaml.safe_load((CHART / "values.yaml").read_text())["bundled"]
    for store in ["postgres", "clickhouse", "valkey"]:
        assert values[store]["image"] == compose[store]["image"], store


def test_the_gateway_runs_this_release_hardened_as_compose_runs_it(default):
    deployment = one(default, "Deployment", "kaeso-gateway")
    pod = deployment["spec"]["template"]["spec"]
    [gateway] = pod["containers"]
    assert gateway["image"] == f"ghcr.io/logicplanes/kaeso-gateway:{VERSION}"
    assert pod["terminationGracePeriodSeconds"] == 75, "the gateway's own grace and its last writes"
    # The pause, the gateway's 30 seconds for streams and up to 30 more for its last writes.
    assert gateway["lifecycle"]["preStop"]["sleep"]["seconds"] + 30 + 30 <= pod["terminationGracePeriodSeconds"]
    assert pod["securityContext"]["runAsNonRoot"] and pod["securityContext"]["runAsUser"] == 65532
    assert gateway["securityContext"] == {
        "readOnlyRootFilesystem": True,
        "allowPrivilegeEscalation": False,
        "capabilities": {"drop": ["ALL"]},
    }
    assert gateway["readinessProbe"]["httpGet"] == {"path": "/readyz", "port": "http"}
    assert gateway["livenessProbe"]["httpGet"] == {"path": "/healthz", "port": "http"}
    assert {p["name"]: p["containerPort"] for p in gateway["ports"]} == {"http": 8080, "metrics": 9100}
    assert deployment["spec"]["strategy"]["rollingUpdate"]["maxUnavailable"] == 0
    assert not pod["automountServiceAccountToken"]


def test_the_gateway_reads_secrets_only_from_secrets_and_knows_it_runs_on_helm(default):
    [gateway] = one(default, "Deployment", "kaeso-gateway")["spec"]["template"]["spec"]["containers"]
    env = env_of(gateway)
    assert env["KAESO_UPDATES_INSTALLED_WITH"]["value"] == "helm"
    assert env["KAESO_PUBLIC_URL"]["value"] == URL
    assert env["KAESO_METRICS_LISTEN"]["value"] == "0.0.0.0:9100"
    for name in SECRETS & env.keys():
        assert "value" not in env[name], f"{name} is a literal"
    assert env["KAESO_POSTGRES_URL"]["valueFrom"]["secretKeyRef"] == {"name": "pg", "key": "url"}
    mount = next(m for m in gateway["volumeMounts"] if m["name"] == "master-keys")
    assert env["KAESO_MASTER_KEYS_FILE"]["value"] == f"{mount['mountPath']}/master-keys"
    assert "KAESO_MASTER_KEYS" not in env, "as a file, never an environment variable"


def test_the_gateways_usage_spool_is_a_folder_of_the_pod_unless_a_claim_is_named(default):
    def spool(docs: list[dict]) -> dict:
        pod = one(docs, "Deployment", "kaeso-gateway")["spec"]["template"]["spec"]
        [gateway] = pod["containers"]
        [mount] = [m for m in gateway["volumeMounts"] if m["name"] == "usage-spool"]
        assert mount["mountPath"] == "/var/lib/kaeso/spool"
        [volume] = [v for v in pod["volumes"] if v["name"] == "usage-spool"]
        return {key: value for key, value in volume.items() if key != "name"}

    assert spool(default) == {"emptyDir": {}}
    claimed = render(*STORES, "--set", "gateway.usageSpool.existingClaim=kaeso-spool")
    assert spool(claimed) == {"persistentVolumeClaim": {"claimName": "kaeso-spool"}}


def test_without_clickhouse_the_gateway_keeps_no_request_logs():
    docs = render("--set", "postgres.existingSecret=pg", "--set", "valkey.existingSecret=vk")
    [gateway] = one(docs, "Deployment", "kaeso-gateway")["spec"]["template"]["spec"]["containers"]
    assert "KAESO_CLICKHOUSE_URL" not in env_of(gateway)


def caddy_api_paths() -> list[str]:
    compose = yaml.safe_load((ROOT / "deploy" / "compose.yaml").read_text())
    caddyfile = compose["configs"]["caddyfile"]["content"]
    [line] = [line for line in caddyfile.splitlines() if line.strip().startswith("@api path ")]
    return line.split("path ", 1)[1].split()


def test_the_ingress_sends_the_paths_compose_routes_to_the_gateway_there_and_the_rest_to_the_console(default):
    ingress = one(default, "Ingress", "kaeso")
    [rule] = ingress["spec"]["rules"]
    assert rule["host"] == "kaeso.example.com"
    paths = rule["http"]["paths"]
    gateway = [p["path"] for p in paths if p["backend"]["service"]["name"] == "kaeso-gateway"]
    assert all(p["pathType"] == "Prefix" for p in paths)
    # Caddy names /mcp and /mcp/* apart; a Kubernetes prefix covers both.
    expected = sorted({p.removesuffix("/*") for p in caddy_api_paths()})
    assert sorted(gateway) == expected
    assert paths[-1]["path"] == "/" and paths[-1]["backend"]["service"]["name"] == "kaeso-console"
    assert ingress["spec"]["tls"] == [{"hosts": ["kaeso.example.com"], "secretName": "kaeso-tls"}]


def test_an_nginx_ingress_lets_streams_stay_silent_and_large_bodies_through():
    docs = render(*STORES, "--set", "ingress.className=nginx", "--set", "ingress.tls.certManager.issuer=letsencrypt")
    annotations = one(docs, "Ingress", "kaeso")["metadata"]["annotations"]
    assert annotations["nginx.ingress.kubernetes.io/proxy-read-timeout"] == "3600"
    assert annotations["nginx.ingress.kubernetes.io/proxy-body-size"] == "64m"
    assert annotations["nginx.ingress.kubernetes.io/proxy-buffering"] == "off"
    assert annotations["cert-manager.io/cluster-issuer"] == "letsencrypt"
    plain = one(render(*STORES), "Ingress", "kaeso")["metadata"]["annotations"]
    assert not any(k.startswith("nginx.") for k in plain or {})


def test_behind_nginx_the_gateway_keeps_idle_connections_longer_than_nginx_unless_told_otherwise():
    setting = "KAESO_SERVER_HEADER_READ_TIMEOUT"
    nginx = ["--set", "ingress.className=nginx"]

    def of(*args: str) -> dict:
        return env_of(one(render(*STORES, *args), "Deployment", "kaeso-gateway")["spec"]["template"]["spec"]["containers"][0])

    assert of(*nginx)[setting]["value"] == "75s", "ingress-nginx keeps them for 60 seconds"
    assert setting not in of()
    assert setting not in of(*nginx, "--set", "ingress.enabled=false")
    assert of(*nginx, "--set", f"gateway.env.{setting}=90s")[setting]["value"] == "90s"
    assert setting not in of(*nginx, "--set", "gateway.config.server.header_read_timeout=90s")


def test_an_http_route_sends_the_same_paths(default):
    docs = render(*STORES, "--set", "httpRoute.enabled=true", "--set", "httpRoute.parentRefs[0].name=public", "--set", "ingress.enabled=false")
    route = one(docs, "HTTPRoute", "kaeso")
    assert route["spec"]["hostnames"] == ["kaeso.example.com"]
    gateway, console = route["spec"]["rules"]
    ingress = one(default, "Ingress", "kaeso")["spec"]["rules"][0]["http"]["paths"]
    assert [m["path"]["value"] for m in gateway["matches"]] == [p["path"] for p in ingress[:-1]]
    assert gateway["backendRefs"] == [{"name": "kaeso-gateway", "port": 8080}]
    assert console == {"matches": [{"path": {"type": "PathPrefix", "value": "/"}}], "backendRefs": [{"name": "kaeso-console", "port": 3000}]}
    assert not [d for d in docs if d["kind"] == "Ingress"]
    assert "set httpRoute.parentRefs" in refused("--set", f"publicUrl={URL}", *STORES, "--set", "httpRoute.enabled=true")


API = ["--set", "apiUrl=https://LLM.example.com/"]
ROUTE = ["--set", "httpRoute.enabled=true", "--set", "httpRoute.parentRefs[0].name=public"]


def test_an_api_url_adds_a_host_that_serves_only_the_model_api():
    before = render(*STORES, *ROUTE)
    docs = render(*STORES, *ROUTE, *API)
    ingress = one(docs, "Ingress", "kaeso-api")
    [rule] = ingress["spec"]["rules"]
    assert rule["host"] == "llm.example.com"
    paths = [(p["path"], p["pathType"], p["backend"]["service"]) for p in rule["http"]["paths"]]
    service = {"name": "kaeso-gateway", "port": {"name": "http"}}
    assert paths == [(path, "Prefix", service) for path in ("/v1", "/v1beta", "/v2")]
    assert "defaultBackend" not in ingress["spec"]
    assert ingress["spec"]["tls"] == [{"hosts": ["llm.example.com"], "secretName": "kaeso-api-tls"}]
    route = one(docs, "HTTPRoute", "kaeso-api")
    assert route["spec"]["hostnames"] == ["llm.example.com"]
    assert route["spec"]["parentRefs"] == [{"name": "public"}]
    [only] = route["spec"]["rules"]
    assert [m["path"] for m in only["matches"]] == [{"type": "PathPrefix", "value": path} for path in ("/v1", "/v1beta", "/v2")]
    assert only["backendRefs"] == [{"name": "kaeso-gateway", "port": 8080}]
    for kind in ("Ingress", "HTTPRoute"):
        assert one(docs, kind, "kaeso") == one(before, kind, "kaeso"), "the install's own host keeps every path"
    for workload in (one(docs, "Deployment", "kaeso-gateway"), one(docs, "Job", "kaeso-migrate")):
        [container] = workload["spec"]["template"]["spec"]["containers"]
        env = env_of(container)
        assert env["KAESO_API_URL"]["value"] == "https://LLM.example.com/"
        assert "KAESO_PUBLIC_URL_SERVES_API" not in env


def test_the_api_host_has_annotations_and_a_certificate_of_its_own():
    docs = render(
        *STORES, *ROUTE, *API,
        "--set", "ingress.className=nginx", "--set", "ingress.tls.certManager.issuer=letsencrypt",
        "--set", "ingress.annotations.sign-in=proxy", "--set", "httpRoute.annotations.sign-in=proxy",
        "--set", "ingress.api.annotations.rate=high", "--set", "ingress.api.tls.secretName=llm",
        "--set", "httpRoute.api.annotations.rate=high", "--set", "httpRoute.api.parentRefs[0].name=apps",
    )
    ingress = one(docs, "Ingress", "kaeso-api")
    annotations = ingress["metadata"]["annotations"]
    assert annotations["rate"] == "high" and "sign-in" not in annotations, "apps can't pass what keeps people out of the console"
    assert annotations["cert-manager.io/cluster-issuer"] == "letsencrypt"
    assert annotations["nginx.ingress.kubernetes.io/proxy-read-timeout"] == "3600"
    assert ingress["spec"]["ingressClassName"] == "nginx"
    assert ingress["spec"]["tls"] == [{"hosts": ["llm.example.com"], "secretName": "llm"}]
    route = one(docs, "HTTPRoute", "kaeso-api")
    assert route["metadata"]["annotations"] == {"rate": "high"}
    assert route["spec"]["parentRefs"] == [{"name": "apps"}]


@pytest.mark.parametrize("language", ["en", "de", "zh-CN"])
def test_the_chart_takes_the_values_the_docs_show_for_a_separate_hostname(language, tmp_path):
    page = (ROOT / "apps" / "docs" / "content" / language / "self-hosting" / "domains-and-tls.md").read_text()
    [shown] = re.findall(r'```yaml title="values.yaml"\n(.*?)```', page, re.S)
    (tmp_path / "values.yaml").write_text(shown)
    docs = render(*STORES, "--values", str(tmp_path / "values.yaml"))
    assert one(docs, "Ingress", "kaeso-api")["spec"]["tls"][0]["secretName"] == "llm-example-com-tls"
    assert any("auth-url" in name for name in one(docs, "Ingress", "kaeso")["metadata"]["annotations"])
    assert not one(docs, "Ingress", "kaeso-api")["metadata"]["annotations"]


def test_without_an_api_url_nothing_changes(default):
    names = [(d["kind"], d["metadata"]["name"]) for d in default]
    assert ("Ingress", "kaeso-api") not in names
    [gateway] = one(default, "Deployment", "kaeso-gateway")["spec"]["template"]["spec"]["containers"]
    assert not {"KAESO_API_URL", "KAESO_PUBLIC_URL_SERVES_API"} & env_of(gateway).keys()
    same = render(*STORES, "--set", "apiUrl=https://Kaeso.example.com")
    assert [(d["kind"], d["metadata"]["name"]) for d in same] == names, "publicUrl's own host needs no second Ingress"


def test_public_url_stops_serving_the_model_api_only_beside_an_api_url():
    docs = render(*STORES, *API, "--set", "publicUrlServesApi=false")
    [gateway] = one(docs, "Deployment", "kaeso-gateway")["spec"]["template"]["spec"]["containers"]
    assert env_of(gateway)["KAESO_PUBLIC_URL_SERVES_API"]["value"] == "false"
    base = ["--set", f"publicUrl={URL}", *STORES]
    assert "set apiUrl, such as https://llm.example.com" in refused(*base, "--set", "publicUrlServesApi=false")
    for where in ("gateway.env.KAESO_API_URL=https://llm.example.com", "gateway.config.api_url=https://llm.example.com"):
        assert "set apiUrl instead" in refused(*base, "--set", where)
    for where in ("gateway.env.KAESO_PUBLIC_URL_SERVES_API=false", "gateway.config.public_url_serves_api=false"):
        assert "set publicUrlServesApi instead" in refused(*base, "--set", where)
    for url in ("http://llm.example.com", "https://llm.example.com/v1", "https://ada@llm.example.com", "llm.example.com"):
        assert "apiUrl" in refused(*base, "--set", f"apiUrl={url}"), url


def test_migrations_run_once_before_the_gateways_change_with_the_gateways_settings(default, bundled):
    job = one(default, "Job", "kaeso-migrate")
    assert job["metadata"]["annotations"]["helm.sh/hook"] == "pre-install,pre-upgrade"
    [migrate] = job["spec"]["template"]["spec"]["containers"]
    [gateway] = one(default, "Deployment", "kaeso-gateway")["spec"]["template"]["spec"]["containers"]
    assert migrate["args"] == ["migrate"] and migrate["image"] == gateway["image"]
    assert migrate["env"] == gateway["env"]
    assert migrate["securityContext"] == gateway["securityContext"]
    assert "serviceAccountName" not in job["spec"]["template"]["spec"], "the namespace's default account, as nothing else exists yet"
    # The bundled stores start with the release, so the first migration waits for them.
    assert one(bundled, "Job", "kaeso-migrate")["metadata"]["annotations"]["helm.sh/hook"] == "post-install,pre-upgrade"
    assert not [d for d in render(*STORES, "--set", "migrations.enabled=false") if d["kind"] == "Job"]


def test_the_migration_gets_an_account_labels_and_annotations_of_its_own_for_a_service_mesh():
    mesh = [
        "--set", "migrations.serviceAccount.create=true",
        "--set-string", r"migrations.serviceAccount.annotations.example\.com/role=migrate",
        "--set-string", r"migrations.podLabels.sidecar\.istio\.io/inject=true",
        "--set-string", r"migrations.podAnnotations.sidecar\.istio\.io/nativeSidecar=true",
    ]
    for stores, hook in ((STORES, "pre-install,pre-upgrade"), (["--set", "bundled.enabled=true"], "post-install,pre-upgrade")):
        docs = render(*stores, *mesh)
        account = one(docs, "ServiceAccount", "kaeso-migrate")
        job = one(docs, "Job", "kaeso-migrate")
        annotations = account["metadata"]["annotations"]
        assert annotations["example.com/role"] == "migrate"
        assert annotations["helm.sh/hook"] == job["metadata"]["annotations"]["helm.sh/hook"] == hook
        assert int(annotations["helm.sh/hook-weight"]) < int(job["metadata"]["annotations"]["helm.sh/hook-weight"]), "made before the Job"
        assert annotations["helm.sh/hook-delete-policy"] == "before-hook-creation,hook-succeeded", "it leaves with the Job"
        assert account["automountServiceAccountToken"] is False
        pod = job["spec"]["template"]
        assert pod["spec"]["serviceAccountName"] == "kaeso-migrate"
        assert pod["metadata"]["labels"]["sidecar.istio.io/inject"] == "true"
        assert pod["metadata"]["labels"]["app.kubernetes.io/component"] == "migrate"
        assert pod["metadata"]["annotations"] == {"sidecar.istio.io/nativeSidecar": "true"}
        assert one(docs, "Deployment", "kaeso-gateway")["spec"]["template"]["spec"]["serviceAccountName"] == "kaeso"
    named = render(*STORES, *mesh[:2], "--set", "migrations.serviceAccount.name=migrator")
    assert one(named, "ServiceAccount", "migrator")
    own = render(*STORES, "--set", "migrations.serviceAccount.name=migrator")
    assert one(own, "Job", "kaeso-migrate")["spec"]["template"]["spec"]["serviceAccountName"] == "migrator"
    assert [d["metadata"]["name"] for d in own if d["kind"] == "ServiceAccount"] == ["kaeso"], "an account you made is only used"
    # The hook replaces and removes the account it makes, so it may be nobody else's.
    for name, gateway in (("kaeso", []), ("mine", ["--set", "serviceAccount.create=false", "--set", "serviceAccount.name=mine"]), ("default", [])):
        err = refused("--set", f"publicUrl={URL}", *STORES, *gateway, *mesh[:2], "--set", f"migrations.serviceAccount.name={name}")
        assert f"migrations.serviceAccount.name ({name}) is an account other pods run as" in err


def test_the_services_name_the_protocol_a_service_mesh_speaks_to_them(bundled):
    spoken = {d["metadata"]["name"]: [(p["name"], p.get("appProtocol")) for p in d["spec"]["ports"]] for d in bundled if d["kind"] == "Service"}
    assert spoken == {
        "kaeso-gateway": [("http", None)],
        "kaeso-gateway-metrics": [("metrics", None)],
        "kaeso-console": [("http", None)],
        "kaeso-postgres": [("postgres", "tcp")],
        "kaeso-clickhouse": [("clickhouse", "http")],
        "kaeso-valkey": [("valkey", "tcp")],
    }


def held(docs) -> dict[str, str]:
    return {k: base64.b64decode(v).decode() for k, v in one(docs, "Secret", "kaeso-generated")["data"].items()}


def test_the_chart_makes_master_keys_the_gateway_reads_and_keeps_them(default):
    secret = one(default, "Secret", "kaeso-generated")
    annotations = secret["metadata"]["annotations"]
    assert annotations["helm.sh/hook"] == "pre-install,pre-upgrade"
    assert annotations["helm.sh/resource-policy"] == "keep"
    key = held(default)["master-keys"]
    match = re.fullmatch(r"(k[a-z0-9]{10}):([A-Za-z0-9+/=]+)", key)
    assert match and len(base64.b64decode(match.group(2))) == 32, key
    assert "postgres-url" not in secret["data"]
    own = render(*STORES, "--set", "masterKeys.existingSecret=keys", "--set", "masterKeys.key=ring")
    assert not [d for d in own if d["kind"] == "Secret"]
    [volume] = [v for v in one(own, "Deployment", "kaeso-gateway")["spec"]["template"]["spec"]["volumes"] if v["name"] == "master-keys"]
    assert volume["secret"]["secretName"] == "keys" and volume["secret"]["items"] == [{"key": "ring", "path": "master-keys"}]


def test_the_bundled_stores_use_the_generated_credentials_and_compose_settings(bundled):
    data = held(bundled)
    assert data["postgres-url"] == f"postgres://kaeso:{data['postgres-password']}@kaeso-postgres:5432/kaeso"
    assert data["clickhouse-url"] == f"http://kaeso:{data['clickhouse-password']}@kaeso-clickhouse:8123"
    assert data["valkey-url"] == f"redis://:{data['valkey-password']}@kaeso-valkey:6379"
    assert data["postgres-password"] != data["postgres-superuser-password"]
    [gateway] = one(bundled, "Deployment", "kaeso-gateway")["spec"]["template"]["spec"]["containers"]
    assert env_of(gateway)["KAESO_VALKEY_URL"]["valueFrom"]["secretKeyRef"] == {"name": "kaeso-generated", "key": "valkey-url"}
    for store in ["postgres", "clickhouse", "valkey"]:
        assert one(bundled, "StatefulSet", f"kaeso-{store}")["spec"]["replicas"] == 1
        assert one(bundled, "Service", f"kaeso-{store}")
    valkey = one(bundled, "StatefulSet", "kaeso-valkey")["spec"]["template"]["spec"]["containers"][0]
    assert valkey["args"][valkey["args"].index("--maxmemory-policy") + 1] == "noeviction"
    compose = yaml.safe_load((ROOT / "deploy" / "compose.yaml").read_text())["configs"]
    xml = one(bundled, "ConfigMap", "kaeso-bundled")["data"]["clickhouse.xml"]
    removed = re.findall(r"<(\w+) remove=\"1\"/>", compose["clickhouse"]["content"])
    assert removed and re.findall(r"<(\w+) remove=\"1\"/>", xml) == removed


def test_a_longer_time_to_stop_reaches_the_streams():
    def grace(*args: str) -> str | None:
        [gateway] = one(render(*STORES, *args), "Deployment", "kaeso-gateway")["spec"]["template"]["spec"]["containers"]
        return env_of(gateway).get("KAESO_SHUTDOWN_GRACE", {}).get("value")

    longer = ("--set", "gateway.terminationGracePeriodSeconds=600")
    assert grace() is None, "the defaults leave the gateway its own 30 seconds"
    assert grace(*longer) == "555s"
    assert grace(*longer, "--set", "gateway.preStopSeconds=0") == "565s"
    assert grace("--set", "gateway.terminationGracePeriodSeconds=40") is None, "never less than the gateway's own"
    assert grace(*longer, "--set", "gateway.env.KAESO_SHUTDOWN_GRACE=60s") == "60s"
    assert grace(*longer, "--set", "gateway.config.shutdown_grace=60s") is None
    assert grace(*longer, "--set", "gateway.extraEnvFrom[0].secretRef.name=more") is None, "it may be set there"


def test_settings_render_to_the_configuration_file_the_gateway_reads():
    config = {"upstream": {"request_timeout": "900s"}, "cors": {"allowed_origins": "https://app.example.com"}, "postgres": {"pool_size": 30}}
    docs = render(*STORES, "--set-json", f"gateway.config={json.dumps(config)}")
    toml = tomllib.loads(one(docs, "ConfigMap", "kaeso-config")["data"]["kaeso.toml"])
    assert toml == config
    assert tomllib.loads(one(docs, "ConfigMap", "kaeso-migrate")["data"]["kaeso.toml"]) == config
    pod = one(docs, "Deployment", "kaeso-gateway")["spec"]["template"]
    assert env_of(pod["spec"]["containers"][0])["KAESO_CONFIG"]["value"] == "/etc/kaeso/kaeso.toml"
    assert pod["metadata"]["annotations"]["checksum/config"], "a changed file restarts the gateways"


def test_metrics_have_a_service_of_their_own_that_a_service_monitor_scrapes():
    docs = render(*STORES, "--set", "gateway.metrics.serviceMonitor.enabled=true")
    service = one(docs, "Service", "kaeso-gateway-metrics")
    monitor = one(docs, "ServiceMonitor", "kaeso-gateway")
    selected = monitor["spec"]["selector"]["matchLabels"]
    assert selected.items() <= service["metadata"]["labels"].items()
    assert monitor["spec"]["endpoints"] == [{"port": "metrics", "path": "/metrics", "interval": "30s"}]
    assert [p["port"] for p in one(docs, "Service", "kaeso-gateway")["spec"]["ports"]] == [8080]


def test_scaling_takes_an_autoscaler_and_keeps_one_pod_through_disruptions():
    docs = render(*STORES, "--set", "gateway.autoscaling.enabled=true")
    assert "replicas" not in one(docs, "Deployment", "kaeso-gateway")["spec"]
    assert one(docs, "HorizontalPodAutoscaler", "kaeso-gateway")["spec"]["minReplicas"] == 2
    assert one(docs, "PodDisruptionBudget", "kaeso-gateway")["spec"]["maxUnavailable"] == 1


def test_the_console_runs_read_only_with_caddys_scratch_space(default):
    pod = one(default, "Deployment", "kaeso-console")["spec"]["template"]["spec"]
    [console] = pod["containers"]
    assert console["image"] == f"ghcr.io/logicplanes/kaeso-console:{VERSION}"
    assert console["securityContext"]["readOnlyRootFilesystem"]
    assert sorted(m["mountPath"] for m in console["volumeMounts"]) == ["/tmp", "/var/lib/console/config", "/var/lib/console/data"]


@pytest.mark.parametrize("value", [None, "true"])
def test_search_engines_is_one_value_the_gateway_and_the_console_both_get(value):
    docs = render(*STORES, *(("--set", f"searchEngines={value}") if value else ()))
    expected = value or "false"
    for name in ("kaeso-gateway", "kaeso-console"):
        [container] = one(docs, "Deployment", name)["spec"]["template"]["spec"]["containers"]
        assert env_of(container)["KAESO_SEARCH_ENGINES"] == {"name": "KAESO_SEARCH_ENGINES", "value": expected}, name


def test_search_engines_set_for_the_gateway_alone_is_refused():
    extra = "gateway.extraEnv[0]"
    for where in (
        ["gateway.env.KAESO_SEARCH_ENGINES=true"],
        ["gateway.config.search_engines=true"],
        [f"{extra}.name=KAESO_SEARCH_ENGINES", f"{extra}.value=true"],
        [f"{extra}.name=KAESO_SEARCH_ENGINES", f"{extra}.valueFrom.secretKeyRef.name=kaeso", f"{extra}.valueFrom.secretKeyRef.key=search"],
    ):
        sets = [arg for value in where for arg in ("--set", value)]
        assert "set searchEngines instead: the console reads it too" in refused("--set", f"publicUrl={URL}", *STORES, *sets), where
    docs = render(*STORES, "--set", f"{extra}.name=KAESO_OTHER", "--set-string", f"{extra}.value=1")
    [gateway] = one(docs, "Deployment", "kaeso-gateway")["spec"]["template"]["spec"]["containers"]
    assert env_of(gateway)["KAESO_OTHER"]["value"] == "1", "other variables still pass"


def test_a_digest_pins_an_image():
    digest = "sha256:" + "a" * 64
    docs = render(*STORES, "--set", f"gateway.image.digest={digest}")
    [gateway] = one(docs, "Deployment", "kaeso-gateway")["spec"]["template"]["spec"]["containers"]
    assert gateway["image"] == f"ghcr.io/logicplanes/kaeso-gateway@{digest}"


def test_the_chart_says_what_it_needs_and_refuses_values_it_doesnt_know():
    assert "set publicUrl" in refused(*STORES)
    assert "set postgres.existingSecret" in refused("--set", f"publicUrl={URL}")
    assert "replicas" in refused("--set", f"publicUrl={URL}", *STORES, "--set", "gateway.replicas=3")
    assert "transport" in refused("--set", f"publicUrl={URL}", *STORES, "--set", "mail.transport=smtps")


STORE_NAMES = ["postgres", "clickhouse", "valkey"]
PORTS = {"postgres": 5432, "clickhouse": 8123, "valkey": 6379}
URLS = {
    "postgres": "postgres://kaeso:{}@kaeso-postgres:5432/kaeso",
    "clickhouse": "http://kaeso:{}@kaeso-clickhouse:8123",
    "valkey": "redis://:{}@kaeso-valkey:6379",
}
VARIABLES = {"postgres": "KAESO_POSTGRES_URL", "clickhouse": "KAESO_CLICKHOUSE_URL", "valkey": "KAESO_VALKEY_URL"}
FILES = {"postgres": "postgres-init.sh", "clickhouse": "clickhouse.xml"}
PASSWORDS = {"postgres": ["postgres-password", "postgres-superuser-password"], "clickhouse": ["clickhouse-password"], "valkey": ["valkey-password"]}


def mix(bundled: set[str], shorthand: bool) -> list[str]:
    """Bundles these stores with their own switches, or with bundled.enabled and switches off for the
    rest, and gives every other store a Secret."""
    args = ["--set", "bundled.enabled=true"] if shorthand else []
    for store in STORE_NAMES:
        if shorthand and store not in bundled:
            args += ["--set", f"bundled.{store}.enabled=false"]
        if not shorthand and store in bundled:
            args += ["--set", f"bundled.{store}.enabled=true"]
        if store not in bundled:
            args += ["--set", f"{store}.existingSecret={store}-secret"]
    return args


MIXES = [
    pytest.param(set(stores), shorthand, id=f"{'+'.join(stores) or 'none'}-{'shorthand' if shorthand else 'own'}")
    for n in range(4)
    for stores in itertools.combinations(STORE_NAMES, n)
    for shorthand in (False, True)
    if stores or not shorthand
]


@pytest.mark.parametrize(("bundled", "shorthand"), MIXES)
def test_each_store_is_bundled_or_brought_on_its_own(bundled, shorthand):
    docs = render(*mix(bundled, shorthand))

    def names(kind: str) -> set[str]:
        return {d["metadata"]["name"] for d in docs if d["kind"] == kind}

    assert names("StatefulSet") == {f"kaeso-{s}" for s in bundled}
    assert names("Service") - {"kaeso-gateway", "kaeso-gateway-metrics", "kaeso-console"} == {f"kaeso-{s}" for s in bundled}
    for store in bundled:
        [port] = one(docs, "Service", f"kaeso-{store}")["spec"]["ports"]
        assert port["port"] == PORTS[store]
    files = {FILES[s] for s in bundled if s in FILES}
    if files:
        assert set(one(docs, "ConfigMap", "kaeso-bundled")["data"]) == files
    else:
        assert "kaeso-bundled" not in names("ConfigMap"), "a bundled Valkey alone needs no files"

    [gateway] = one(docs, "Deployment", "kaeso-gateway")["spec"]["template"]["spec"]["containers"]
    env = env_of(gateway)
    for store in STORE_NAMES:
        ref = env[VARIABLES[store]]["valueFrom"]["secretKeyRef"]
        expected = {"name": "kaeso-generated", "key": f"{store}-url"} if store in bundled else {"name": f"{store}-secret", "key": "url"}
        assert ref == expected, store

    data = held(docs)
    expected_keys = {"master-keys"} | {k for s in bundled for k in [*PASSWORDS[s], f"{s}-url"]}
    assert set(data) == expected_keys
    for store in bundled:
        assert data[f"{store}-url"] == URLS[store].format(data[PASSWORDS[store][0]])

    hook = one(docs, "Job", "kaeso-migrate")["metadata"]["annotations"]["helm.sh/hook"]
    waits = bool(bundled & {"postgres", "clickhouse"})
    assert hook == ("post-install,pre-upgrade" if waits else "pre-install,pre-upgrade"), "the Job waits for a bundled store it connects to"


def test_bundled_enabled_alone_still_bundles_all_three(bundled):
    assert {d["metadata"]["name"] for d in bundled if d["kind"] == "StatefulSet"} == {f"kaeso-{s}" for s in STORE_NAMES}
    explicit = render("--set", "bundled.enabled=true", *(a for s in STORE_NAMES for a in ("--set", f"bundled.{s}.enabled=null")))
    assert [d["metadata"]["name"] for d in explicit if d["kind"] == "StatefulSet"] == [d["metadata"]["name"] for d in bundled if d["kind"] == "StatefulSet"]


def test_a_bundled_clickhouse_alone_keeps_the_request_logs_beside_stores_you_bring():
    docs = render("--set", "bundled.clickhouse.enabled=true", "--set", "postgres.existingSecret=pg", "--set", "valkey.existingSecret=vk")
    [gateway] = one(docs, "Deployment", "kaeso-gateway")["spec"]["template"]["spec"]["containers"]
    assert env_of(gateway)["KAESO_CLICKHOUSE_URL"]["valueFrom"]["secretKeyRef"] == {"name": "kaeso-generated", "key": "clickhouse-url"}
    assert env_of(gateway)["KAESO_POSTGRES_URL"]["valueFrom"]["secretKeyRef"] == {"name": "pg", "key": "url"}


def test_without_clickhouse_the_other_stores_can_still_be_bundled():
    docs = render("--set", "bundled.enabled=true", "--set", "bundled.clickhouse.enabled=false")
    [gateway] = one(docs, "Deployment", "kaeso-gateway")["spec"]["template"]["spec"]["containers"]
    assert "KAESO_CLICKHOUSE_URL" not in env_of(gateway)
    assert "clickhouse-url" not in one(docs, "Secret", "kaeso-generated")["data"]


def test_no_store_bundled_and_master_keys_of_your_own_need_no_generated_secret():
    docs = render(*STORES, "--set", "masterKeys.existingSecret=keys", *(a for s in STORE_NAMES for a in ("--set", f"bundled.{s}.enabled=false")))
    assert not [d for d in docs if d["kind"] == "Secret"]
    valkey = render("--set", "bundled.valkey.enabled=true", "--set", "postgres.existingSecret=pg", "--set", "masterKeys.existingSecret=keys")
    assert set(one(valkey, "Secret", "kaeso-generated")["data"]) == {"valkey-password", "valkey-url"}


@pytest.mark.parametrize("store", STORE_NAMES)
@pytest.mark.parametrize("how", ["bundled.enabled=true", "bundled.{}.enabled=true"])
def test_a_store_both_bundled_and_given_a_secret_is_refused(store, how):
    others = [a for s in STORE_NAMES if s != store for a in ("--set", f"{s}.existingSecret={s}-secret")] if "{}" in how else []
    err = refused("--set", f"publicUrl={URL}", "--set", how.format(store), "--set", f"{store}.existingSecret=mine", *others)
    assert (
        f"{store} is both bundled and given {store}.existingSecret (mine): set bundled.{store}.enabled to false to use the Secret, "
        f"or remove {store}.existingSecret to bundle it"
    ) in err


@pytest.mark.parametrize("store", ["postgres", "valkey"])
def test_a_required_store_neither_bundled_nor_given_a_secret_is_refused(store):
    other = "valkey" if store == "postgres" else "postgres"
    err = refused("--set", f"publicUrl={URL}", "--set", f"{other}.existingSecret=theirs")
    assert f"set {store}.existingSecret to the Secret with its URL, or bundled.enabled to try Kaeso out" in err
    err = refused("--set", f"publicUrl={URL}", "--set", "bundled.enabled=true", "--set", f"bundled.{store}.enabled=false")
    assert f"set {store}.existingSecret to the Secret with its URL, or bundled.{store}.enabled to true to bundle it" in err


def test_an_upgrade_preview_without_the_cluster_migrates_first_as_before():
    # An upgrade that creates a bundled store migrates after it; only the kind test sees a cluster.
    for args in (mix({"postgres"}, shorthand=False), mix({"clickhouse"}, shorthand=False), mix({"valkey"}, shorthand=False), STORES):
        docs = render(*args, "--is-upgrade")
        assert one(docs, "Job", "kaeso-migrate")["metadata"]["annotations"]["helm.sh/hook"].endswith(",pre-upgrade"), args


@pytest.mark.parametrize("value", ["yes", "1", "[]"])
def test_a_store_switch_takes_only_true_false_or_nothing(value):
    err = refused("--set", f"publicUrl={URL}", *STORES, "--set-json", f'bundled.postgres.enabled={json.dumps(value) if value == "yes" else value}')
    assert "/bundled/postgres/enabled" in err


def test_network_policies_let_only_the_gateway_and_the_migration_reach_each_bundled_store():
    assert not [d for d in render("--set", "bundled.enabled=true") if d["kind"] == "NetworkPolicy"], "off unless asked for"
    backup = {"podSelector": {"matchLabels": {"app": "backup"}}}
    docs = render("--set", "bundled.enabled=true", "--set", "networkPolicy.enabled=true", "--set-json", f"networkPolicy.storeClients=[{json.dumps(backup)}]")
    policies = {d["metadata"]["name"]: d["spec"] for d in docs if d["kind"] == "NetworkPolicy"}
    assert set(policies) == {"kaeso-postgres", "kaeso-clickhouse", "kaeso-valkey"}
    pods = lambda component: {"app.kubernetes.io/name": "kaeso", "app.kubernetes.io/instance": "kaeso", "app.kubernetes.io/component": component}
    for store, port, clients in (("postgres", 5432, ["gateway", "migrate"]), ("clickhouse", 8123, ["gateway", "migrate"]), ("valkey", 6379, ["gateway"])):
        spec = policies[f"kaeso-{store}"]
        assert spec["podSelector"]["matchLabels"] == pods(store)
        assert spec["policyTypes"] == ["Ingress", "Egress"] and "egress" not in spec, "the store opens no connection"
        [rule] = spec["ingress"]
        assert rule["from"] == [*({"podSelector": {"matchLabels": pods(c)}} for c in clients), backup], "pods of this release alone: no namespaceSelector"
        assert rule["ports"] == [{"port": port, "protocol": "TCP"}]
        selected = one(docs, "StatefulSet", f"kaeso-{store}")["spec"]["template"]["metadata"]["labels"]
        assert selected.items() >= pods(store).items(), "the policy selects the store's pods"
    for component, kind, name in (("gateway", "Deployment", "kaeso-gateway"), ("migrate", "Job", "kaeso-migrate")):
        assert one(docs, kind, name)["spec"]["template"]["metadata"]["labels"].items() >= pods(component).items()
    only_valkey = render("--set", "bundled.valkey.enabled=true", "--set", "postgres.existingSecret=pg", "--set", "networkPolicy.enabled=true")
    assert [d["metadata"]["name"] for d in only_valkey if d["kind"] == "NetworkPolicy"] == ["kaeso-valkey"], "stores you bring get none"
    for peers in ("backup", "[{}]", '[{"podSelecter": {"matchLabels": {"app": "backup"}}}]'):
        assert "networkPolicy/storeClients" in refused("--set", f"publicUrl={URL}", "--set-json", f"networkPolicy.storeClients={json.dumps(peers) if peers == 'backup' else peers}")


@pytest.mark.skipif(shutil.which("kubeconform") is None, reason="needs kubeconform")
def test_every_rendered_manifest_is_valid_kubernetes(tmp_path):
    full = [
        "--set", "bundled.enabled=true",
        "--set", "gateway.metrics.serviceMonitor.enabled=true",
        "--set", "gateway.autoscaling.enabled=true",
        "--set", "httpRoute.enabled=true",
        "--set", "httpRoute.parentRefs[0].name=public",
        "--set", "networkPolicy.enabled=true",
        "--set", "migrations.serviceAccount.create=true",
        "--set-json", 'gateway.config={"upstream":{"request_timeout":"900s"}}',
    ]
    mixes = [(f"mix-{'-'.join(sorted(m.values[0])) or 'none'}", mix(*m.values)) for m in MIXES if not m.values[1]]
    for name, args in [("default", STORES), ("full", full), *mixes]:
        out = helm("template", "kaeso", str(CHART), "--set", f"publicUrl={URL}", *args).stdout
        (tmp_path / f"{name}.yaml").write_text(out)
    absent = schemas.missing()
    assert not absent, f"schemas missing, which says nothing about the chart: run `python e2e/kubernetes/schemas.py` for {', '.join(absent)}"
    r = subprocess.run(
        [
            "kubeconform", "-strict", "-summary", "-output", "json",
            "-schema-location", f"{schemas.FOLDER}/kubernetes/{{{{.ResourceKind}}}}{{{{.KindSuffix}}}}.json",
            "-schema-location", f"{schemas.FOLDER}/resources/{{{{.Group}}}}/{{{{.ResourceKind}}}}_{{{{.ResourceAPIVersion}}}}.json",
            str(tmp_path),
        ],
        capture_output=True,
        text=True,
    )
    found = json.loads(r.stdout)["resources"] or []
    unknown = sorted({f"{f['kind']} ({f['version']})" for f in found if "could not find schema" in f["msg"]})
    assert not unknown, f"schemas missing for what the chart renders now: add {', '.join(unknown)} to SCHEMAS in e2e/kubernetes/schemas.py"
    assert r.returncode == 0, "\n".join(f"{f['filename']}: {f['kind']} {f['name']}: {f['msg']}" for f in found) + r.stderr


def test_a_schema_is_downloaded_again_after_a_failure_and_never_half(tmp_path, monkeypatch):
    replies = [OSError("reset"), b"{", b'{"type": "object"}']

    def answer(url, timeout):
        reply = replies.pop(0)
        if isinstance(reply, OSError):
            raise reply
        return contextlib.closing(io.BytesIO(reply))

    monkeypatch.setattr(schemas.urllib.request, "urlopen", answer)
    assert json.loads(schemas.fetch("https://example.com/a.json", waits=[0, 0])) == {"type": "object"}
    replies[:] = [OSError("reset"), OSError("reset")]
    with pytest.raises(SystemExit, match="https://example.com/a.json: reset"):
        schemas.fetch("https://example.com/a.json", waits=[0])


def test_every_schema_comes_from_a_commit():
    for source in schemas.SOURCES.values():
        assert re.fullmatch(r"https://raw\.githubusercontent\.com/[\w.-]+/[\w.-]+/[0-9a-f]{40}", source), source


def test_helm_lint_passes():
    r = helm("lint", str(CHART), "--strict", "--set", f"publicUrl={URL}", "--set", "bundled.enabled=true", check=False)
    assert r.returncode == 0, r.stdout + r.stderr
