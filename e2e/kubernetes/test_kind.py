"""A fresh install of the chart on a kind cluster with the bundled stores and their NetworkPolicies:
the setup link, a request to the mock provider that the request log records, the chart's edge with its
NetworkPolicy, which pods reach the stores, an upgrade that keeps serving, and one that switches a store
to one of your own. Then a second
install that bundles only Valkey, with its NetworkPolicy, in a namespace that enforces the restricted
Pod Security Standard, and whose migration has a service account of its own. And a third whose migration
starts before the stores do, on a ClickHouse volume whose first start was interrupted.

Runs against the cluster of kubectl's current context, with the images CI built loaded into it
(`kind load docker-image`). Set KAESO_TEST_KIND=1 to run it."""

import base64
import contextlib
import json
import os
import re
import socket
import subprocess
import threading
import time
from pathlib import Path

import httpx
import openai
import pytest
import yaml

pytestmark = pytest.mark.skipif(os.environ.get("KAESO_TEST_KIND") != "1", reason="needs a kind cluster: set KAESO_TEST_KIND=1")

ROOT = Path(__file__).resolve().parents[2]
CHART = ROOT / "deploy" / "helm" / "kaeso"
NAMESPACE = "kaeso"
STORES_NAMESPACE = "stores"
RESTRICTED = "kaeso-restricted"
INTERRUPTED = "kaeso-interrupted"
SETUP_LINK = re.compile(r"(\S+)#token=(\S+)")
# kind keeps a loaded image under Docker Hub's library name.
REGISTRY = "docker.io/library"


def tag_of(variable: str, default: str) -> tuple[str, str]:
    repository, tag = os.environ.get(variable, default).rsplit(":", 1)
    return repository, tag


def run(*args: str, **kwargs) -> subprocess.CompletedProcess:
    return subprocess.run(args, check=True, text=True, capture_output=True, **kwargs)


def kubectl(*args: str, namespace: str = NAMESPACE, **kwargs) -> subprocess.CompletedProcess:
    return run("kubectl", "--namespace", namespace, *args, **kwargs)


def free_port() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def poll(fetch, what: str, seconds: float = 120):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        found = fetch()
        if found:
            return found
        time.sleep(1)
    raise TimeoutError(f"{what} did not happen within {seconds} seconds")


def diagnose(namespace: str = NAMESPACE) -> str:
    out = subprocess.run(
        ["kubectl", "--namespace", namespace, "get", "pods,jobs,replicasets,statefulsets,events", "-o", "wide"], capture_output=True, text=True
    )
    logs = subprocess.run(
        ["kubectl", "--namespace", namespace, "logs", "--tail", "40", "-l", "app.kubernetes.io/component=gateway", "--all-containers"],
        capture_output=True,
        text=True,
    )
    return out.stdout + out.stderr + logs.stdout + logs.stderr


# Stores of your own, outside the release, with the images the chart bundles, and the mock provider.
OWN_STORES = """
apiVersion: apps/v1
kind: Deployment
metadata:
  name: mock
spec:
  selector:
    matchLabels: {app: mock}
  template:
    metadata:
      labels: {app: mock}
    spec:
      containers:
        - name: mock
          image: %(mock)s
          imagePullPolicy: Never
          ports:
            - containerPort: 8080
---
apiVersion: v1
kind: Service
metadata:
  name: mock
spec:
  selector: {app: mock}
  ports:
    - port: 8080
---
apiVersion: apps/v1
kind: Deployment
metadata:
  name: postgres
spec:
  selector:
    matchLabels: {app: postgres}
  template:
    metadata:
      labels: {app: postgres}
    spec:
      containers:
        - name: postgres
          image: %(postgres)s
          env:
            - {name: POSTGRES_USER, value: kaeso}
            - {name: POSTGRES_PASSWORD, value: own-postgres}
            - {name: POSTGRES_DB, value: kaeso}
          readinessProbe:
            exec:
              command: ["pg_isready", "-h", "127.0.0.1", "-U", "kaeso", "-d", "kaeso"]
---
apiVersion: v1
kind: Service
metadata:
  name: postgres
spec:
  selector: {app: postgres}
  ports:
    - port: 5432
---
apiVersion: apps/v1
kind: Deployment
metadata:
  name: clickhouse
spec:
  selector:
    matchLabels: {app: clickhouse}
  template:
    metadata:
      labels: {app: clickhouse}
    spec:
      containers:
        - name: clickhouse
          image: %(clickhouse)s
          env:
            - {name: CLICKHOUSE_USER, value: kaeso}
            - {name: CLICKHOUSE_PASSWORD, value: own-clickhouse}
            - {name: CLICKHOUSE_DB, value: kaeso}
          readinessProbe:
            httpGet: {path: /ping, port: 8123}
---
apiVersion: v1
kind: Service
metadata:
  name: clickhouse
spec:
  selector: {app: clickhouse}
  ports:
    - port: 8123
---
apiVersion: apps/v1
kind: Deployment
metadata:
  name: valkey
spec:
  selector:
    matchLabels: {app: valkey}
  template:
    metadata:
      labels: {app: valkey}
    spec:
      containers:
        - name: valkey
          image: %(valkey)s
          args: ["valkey-server", "--requirepass", "own-valkey", "--maxmemory-policy", "noeviction"]
          readinessProbe:
            exec:
              command: ["sh", "-c", "valkey-cli -a own-valkey --no-auth-warning ping | grep -qx PONG"]
---
apiVersion: v1
kind: Service
metadata:
  name: valkey
spec:
  selector: {app: valkey}
  ports:
    - port: 6379
"""
OWN_URLS = {
    "postgres": f"postgres://kaeso:own-postgres@postgres.{STORES_NAMESPACE}:5432/kaeso",
    "clickhouse": f"http://kaeso:own-clickhouse@clickhouse.{STORES_NAMESPACE}:8123",
    "valkey": f"redis://:own-valkey@valkey.{STORES_NAMESPACE}:6379",
}


@pytest.fixture(scope="module")
def own_stores():
    mock, mock_tag = tag_of("KAESO_TEST_MOCK_IMAGE", "kaeso-mock:ci")
    bundled = yaml.safe_load((CHART / "values.yaml").read_text())["bundled"]
    images = {store: bundled[store]["image"] for store in ("postgres", "clickhouse", "valkey")}
    run("kubectl", "create", "namespace", STORES_NAMESPACE)
    try:
        kubectl("apply", "-f", "-", namespace=STORES_NAMESPACE, input=OWN_STORES % {"mock": f"{REGISTRY}/{mock}:{mock_tag}", **images})
        for name in ("mock", "postgres", "clickhouse", "valkey"):
            try:
                kubectl("rollout", "status", f"deployment/{name}", "--timeout=5m", namespace=STORES_NAMESPACE)
            except subprocess.CalledProcessError as e:
                raise AssertionError(f"{name} did not start: {e.stderr}\n{diagnose(STORES_NAMESPACE)}") from e
        yield OWN_URLS
    finally:
        subprocess.run(["kubectl", "delete", "namespace", STORES_NAMESPACE, "--wait=false"], check=False)


def base_values(url: str) -> list[str]:
    gateway, gateway_tag = tag_of("KAESO_TEST_GATEWAY_IMAGE", "kaeso-gateway:ci")
    console, console_tag = tag_of("KAESO_TEST_CONSOLE_IMAGE", "kaeso-console:ci")
    return [
        "--set", f"publicUrl={url}",
        "--set", f"image.registry={REGISTRY}",
        "--set", "image.pullPolicy=Never",
        "--set", f"gateway.image.repository={gateway}",
        "--set", f"gateway.image.tag={gateway_tag}",
        "--set", f"console.image.repository={console}",
        "--set", f"console.image.tag={console_tag}",
        "--set", "ingress.enabled=false",
        "--set", "mail.transport=log",
        "--set-string", "gateway.env.KAESO_KPMR_SYNC=false",
        "--set-string", "gateway.env.KAESO_UPDATES_CHECK=false",
        "--set-string", f"gateway.env.KAESO_PROVIDERS_OPENAI_BASE_URL=http://mock.{STORES_NAMESPACE}:8080",
    ]


def ready_pod(namespace: str, release: str, component: str) -> str | None:
    selector = f"app.kubernetes.io/instance={release},app.kubernetes.io/component={component}"
    pods = json.loads(kubectl("get", "pods", "-l", selector, "-o", "json", namespace=namespace).stdout)["items"]
    for pod in pods:
        conditions = pod["status"].get("conditions", [])
        if not pod["metadata"].get("deletionTimestamp") and any(c["type"] == "Ready" and c["status"] == "True" for c in conditions):
            return pod["metadata"]["name"]
    return None


def ready_gateway(namespace: str, release: str) -> str | None:
    return ready_pod(namespace, release, "gateway")


class Migration:
    """What the migration Job's pods were and said; the Job is gone once it succeeded."""

    def __init__(self, namespace: str):
        self.namespace = namespace
        self.pods: dict[str, dict] = {}
        self.logs: dict[str, str] = {}
        self.over = threading.Event()
        self.watching = threading.Thread(target=self.watch)

    def watch(self) -> None:
        selector = "app.kubernetes.io/component=migrate"
        while not self.over.is_set():
            r = subprocess.run(
                ["kubectl", "--namespace", self.namespace, "get", "pods", "-l", selector, "-o", "json"], capture_output=True, text=True
            )
            for pod in json.loads(r.stdout or "{}").get("items", []):
                name = pod["metadata"]["name"]
                self.pods[name] = pod
                r = subprocess.run(["kubectl", "--namespace", self.namespace, "logs", "--container", "migrate", name], capture_output=True, text=True)
                if len(r.stdout) > len(self.logs.get(name, "")):
                    self.logs[name] = r.stdout
            self.over.wait(0.5)


@contextlib.contextmanager
def following_the_migration(namespace: str):
    migration = Migration(namespace)
    migration.watching.start()
    try:
        yield migration
    finally:
        migration.over.set()
        migration.watching.join()


def installed(release: str, namespace: str, values: list[str], migration: Migration | None = None, wait: bool = True):
    port = int(next(v.split(":")[-1] for v in values if v.startswith("publicUrl=")))
    url = f"http://localhost:{port}"
    forwards: list[subprocess.Popen] = []

    def healthy() -> bool:
        try:
            return httpx.get(f"{url}/healthz", timeout=2).status_code == 200
        except httpx.HTTPError:
            return False

    # A port-forward stays with the pod it started on, so after a rollout it starts again on a
    # gateway that is ready and not stopping.
    def forward() -> None:
        for old in forwards:
            old.terminate()
            old.wait()
        pod = poll(lambda: ready_gateway(namespace, release), "a ready gateway", seconds=120)
        forwards.append(
            subprocess.Popen(
                ["kubectl", "--namespace", namespace, "port-forward", f"pod/{pod}", f"{port}:8080"],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
        )
        poll(healthy, "the gateway answering through port-forward", seconds=60)

    try:
        try:
            done = run("helm", "install", release, str(CHART), "--namespace", namespace, *(["--wait"] if wait else []), "--timeout", "10m", *values)
        except subprocess.CalledProcessError as e:
            raise AssertionError(f"helm install failed: {e.stderr}\n{diagnose(namespace)}") from e
        forward()
        yield {
            "url": url,
            "values": values,
            "notes": done.stdout,
            "warnings": done.stderr,
            "migration": migration,
            "release": release,
            "namespace": namespace,
            "forward": forward,
        }
    finally:
        for old in forwards:
            old.terminate()
        subprocess.run(["kubectl", "--namespace", namespace, "get", "all,events"], check=False)
        subprocess.run(["helm", "uninstall", release, "--namespace", namespace, "--wait"], check=False)
        subprocess.run(["kubectl", "delete", "namespace", namespace, "--wait=false"], check=False)


def upgrade(install, *extra: str) -> None:
    namespace = install["namespace"]
    try:
        run("helm", "upgrade", install["release"], str(CHART), "--namespace", namespace, "--wait", "--timeout", "10m", *install["values"], *extra)
    except subprocess.CalledProcessError as e:
        raise AssertionError(f"helm upgrade failed: {e.stderr}\n{diagnose(namespace)}") from e
    install["forward"]()


@pytest.fixture(scope="module")
def install(own_stores):
    port = free_port()
    run("kubectl", "create", "namespace", NAMESPACE)
    values = [
        *base_values(f"http://localhost:{port}"),
        "--set", "bundled.enabled=true",
        "--set", "networkPolicy.enabled=true",
        "--set", "edge.enabled=true",
    ]
    yield from installed("kaeso", NAMESPACE, values)


def set_up(install) -> str:
    url, namespace, release = install["url"], install["namespace"], install["release"]
    printed = kubectl("exec", f"deployment/{release}-gateway", "--", "kaeso-instance", "setup-link", namespace=namespace).stdout
    link = SETUP_LINK.search(printed)
    assert link, printed
    assert link.group(1).startswith(url), "the setup link opens the install's own address"
    http = httpx.Client(base_url=url, headers={"origin": url}, timeout=30)
    r = http.post(
        "/platform/v1/auth/setup",
        json={
            "token": link.group(2),
            "email": "owner@example.com",
            "name": "Owner",
            "password": "correct horse battery",
            "org_name": "First org",
        },
    )
    assert r.status_code == 200, r.text

    def post(path: str, body: dict) -> dict:
        r = http.post(f"/platform/v1{path}", json=body)
        assert r.status_code in (200, 201), f"{path}: {r.status_code} {r.text}"
        return r.json()

    org = http.get("/platform/v1/auth/session").json()["memberships"][0]["org_id"]
    project = post(f"/orgs/{org}/projects", {"name": "First project"})["id"]
    base = f"/orgs/{org}/projects/{project}"
    post(f"/orgs/{org}/credentials", {"provider": "openai", "name": "OpenAI", "secret": "sk-test-kind-openai"})
    post(f"{base}/models", {"provider": "openai", "model_id": "gpt-6-luna"})
    secret = post(f"{base}/keys", {"name": "kind"})["secret"]
    install["http"] = http
    install["base"] = base
    return secret


@pytest.fixture(scope="module")
def key(install) -> str:
    return set_up(install)


def ask(install, key: str, tag: str | None = None) -> None:
    client = openai.OpenAI(base_url=f"{install['url']}/v1", api_key=key, max_retries=0)
    headers = {"kaeso-tags": tag} if tag else None
    reply = client.chat.completions.create(model="gpt-6-luna", messages=[{"role": "user", "content": "Hello"}], extra_headers=headers)
    assert reply.choices[0].message.content


def logs(install, **query) -> list[dict]:
    r = install["http"].get(f"/platform/v1{install['base']}/logs", params=query)
    if r.status_code == 503:
        return []
    assert r.status_code == 200, r.text
    return r.json().get("data", [])


def logged(install) -> int:
    return len(logs(install))


def has_log(install, log: str) -> bool:
    r = install["http"].get(f"/platform/v1{install['base']}/logs/{log}")
    assert r.status_code in (200, 404, 503), r.text
    return r.status_code == 200


def test_the_notes_say_how_to_get_the_setup_link(install):
    assert "kaeso-instance setup-link" in install["notes"]


def test_a_fresh_install_serves_a_request_and_records_it(install, key):
    ask(install, key)
    poll(lambda: logged(install) >= 1, "the request in the bundled ClickHouse", seconds=60)


@contextlib.contextmanager
def edge_url(install):
    """The edge through a port-forward of its own. To the edge, its callers come from 127.0.0.1."""
    port = free_port()
    pod = poll(lambda: ready_pod(install["namespace"], install["release"], "edge"), "a ready edge")
    forward = subprocess.Popen(
        ["kubectl", "--namespace", install["namespace"], "port-forward", f"pod/{pod}", f"{port}:8080"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
    )
    url = f"http://localhost:{port}"

    def healthy() -> bool:
        try:
            return httpx.get(f"{url}/kaeso-edge/healthz", timeout=2).text == "ok"
        except httpx.HTTPError:
            return False

    try:
        poll(healthy, "the edge answering through port-forward", seconds=60)
        yield url, pod
    finally:
        forward.terminate()
        forward.wait()


def test_the_edge_is_one_address_for_the_console_the_platform_api_and_the_model_api(install, key):
    assert f"http://kaeso-edge.{NAMESPACE}:8080" in install["notes"]
    with edge_url(install) as (url, _):
        page = httpx.get(f"{url}/", timeout=30)
        assert page.status_code == 200 and page.headers["content-type"].startswith("text/html")
        # The session's cookie goes to any port of localhost.
        session = httpx.get(f"{url}/platform/v1/auth/session", cookies=install["http"].cookies, timeout=30)
        assert session.status_code == 200 and session.json()["memberships"], session.text
        client = openai.OpenAI(base_url=f"{url}/v1", api_key=key, max_retries=0)
        ask = {"model": "gpt-6-luna", "messages": [{"role": "user", "content": "Hello"}]}
        assert client.chat.completions.create(**ask).choices[0].message.content
        chunks = list(client.chat.completions.create(**ask, stream=True))
        assert len(chunks) > 1 and "".join(c.choices[0].delta.content or "" for c in chunks if c.choices)


FORGED = "203.0.113.7"


def seen_through_the_edge(install, key: str, tag: str, headers: dict[str, str]) -> str:
    """The client's address in the request log, for a request that sends these headers to the edge."""
    with edge_url(install) as (url, _):
        body = {"model": "gpt-6-luna", "messages": [{"role": "user", "content": "Hello"}]}
        r = httpx.post(f"{url}/v1/chat/completions", json=body, headers={"authorization": f"Bearer {key}", "kaeso-tags": tag, **headers}, timeout=30)
        assert r.status_code == 200, r.text
    [row] = poll(lambda: logs(install, tag=tag), f"the request {tag} in the request log", seconds=60)
    return row["client_ip"]


def test_a_caller_cannot_choose_its_address_through_the_edge(install, key):
    every = {"X-Forwarded-For": FORGED, "X-Real-IP": FORGED, "CF-Connecting-IP": FORGED, "Forwarded": f"for={FORGED}"}
    assert seen_through_the_edge(install, key, "kind-edge-forged", every) == "127.0.0.1", "as it connected"


LOAD = """
ok=0; failed=0; end=$(( $(date +%s) + 600 ))
while [ ! -f /tmp/stop ] && [ "$(date +%s)" -lt "$end" ]; do
  if wget -q -O /dev/null -T 30 --header "Authorization: Bearer $KEY" --header "Content-Type: application/json" \
      --post-data '{"model":"gpt-6-luna","messages":[{"role":"user","content":"Hi"}]}' "http://$TO/v1/chat/completions"; then
    ok=$((ok + 1))
  else
    failed=$((failed + 1))
  fi
  sleep 0.2
done
echo "ok=$ok failed=$failed"
"""


def test_an_upgrade_migrates_first_and_keeps_serving(install, key):
    console, console_tag = tag_of("KAESO_TEST_CONSOLE_IMAGE", "kaeso-console:ci")
    loads = {"load": "kaeso-gateway:8080", "load-edge": "kaeso-edge:8080"}
    for load, to in loads.items():
        kubectl(
            "run", load, f"--image={REGISTRY}/{console}:{console_tag}", "--image-pull-policy=Never", "--restart=Never",
            f"--env=KEY={key}", f"--env=TO={to}", "--command", "--", "sh", "-c", LOAD,
        )
    kubectl("wait", "--for=condition=Ready", *(f"pod/{load}" for load in loads), "--timeout=120s")
    time.sleep(5)
    before = {component: ready_pod(NAMESPACE, install["release"], component) for component in ("gateway", "edge")}
    now = int(time.time())
    upgrade(install, *(arg for component in before for arg in ("--set-string", f"{component}.podAnnotations.kaeso-test/upgraded={now}")))
    for component, pod in before.items():
        assert ready_pod(NAMESPACE, install["release"], component) != pod, f"the upgrade replaced the {component}"
    time.sleep(5)
    for load in loads:
        kubectl("exec", load, "--", "touch", "/tmp/stop")
        kubectl("wait", "--for=jsonpath={.status.phase}=Succeeded", f"pod/{load}", "--timeout=120s")
        counts = dict(part.split("=") for part in kubectl("logs", load).stdout.split())
        assert int(counts["ok"]) > 20 and counts["failed"] == "0", (load, counts)
    jobs = kubectl("get", "jobs", "-o", "name").stdout
    assert "kaeso-migrate" not in jobs, "the migration ran and its Job went away once it succeeded"


def gateways(install) -> dict[str, dict]:
    selector = f"app.kubernetes.io/instance={install['release']},app.kubernetes.io/component=gateway"
    pods = json.loads(kubectl("get", "pods", "-l", selector, "-o", "json", namespace=install["namespace"]).stdout)["items"]
    return {p["metadata"]["name"]: p for p in pods if not p["metadata"].get("deletionTimestamp")}


def both_ready(install) -> bool:
    def ready(pod: dict) -> bool:
        return any(c["type"] == "Ready" and c["status"] == "True" for c in pod["status"].get("conditions", []))

    return sum(ready(p) for p in gateways(install).values()) == 2


def evict(pod: str) -> subprocess.CompletedProcess:
    """What `kubectl drain` asks for each pod of the node."""
    body = {"apiVersion": "policy/v1", "kind": "Eviction", "metadata": {"name": pod, "namespace": NAMESPACE}}
    path = f"/api/v1/namespaces/{NAMESPACE}/pods/{pod}/eviction"
    return subprocess.run(["kubectl", "create", "--raw", path, "-f", "-"], input=json.dumps(body), text=True, capture_output=True)


def test_an_evicted_gateway_finishes_its_request_and_the_budget_keeps_the_other(install, key):
    poll(lambda: both_ready(install), "two ready gateways")
    install["forward"]()
    pod = ready_gateway(NAMESPACE, install["release"])
    [other] = set(gateways(install)) - {pod}
    answers = []

    def slow() -> None:
        # The provider answers after 25 seconds: past the pause before the signal, within the gateway's 30 after it.
        # The gateway asks OpenAI in its Responses format, so the mock needs a stream of that folder; without
        # one it drops the connection instead of answering.
        content = "[mock:fail=gpt-6-luna stream:text-basic-stream 25000] Hello"
        answers.append(httpx.post(
            f"{install['url']}/v1/chat/completions", timeout=90, headers={"authorization": f"Bearer {key}", "kaeso-tags": "kind-evicted"},
            json={"model": "gpt-6-luna", "stream": True, "messages": [{"role": "user", "content": content}]},
        ))

    asking = threading.Thread(target=slow)
    asking.start()
    time.sleep(3)
    first = evict(pod)
    assert first.returncode == 0, first.stderr
    second = evict(other)
    assert second.returncode != 0 and "disruption budget" in second.stderr, "one gateway at a time"
    asking.join()
    assert answers and answers[0].status_code == 200 and "[DONE]" in answers[0].text, answers and answers[0].text
    poll(lambda: both_ready(install), "a gateway in its place", seconds=180)
    install["forward"]()
    poll(lambda: logs(install, tag="kind-evicted"), "the request of the evicted gateway in the request log", seconds=60)


def test_an_evicted_edge_finishes_its_stream(install, key):
    with edge_url(install) as (url, pod):
        content = "[mock:fail=gpt-6-luna stream:text-basic-stream 12000] Hello"
        answers = []

        def slow() -> None:
            body = {"model": "gpt-6-luna", "stream": True, "messages": [{"role": "user", "content": content}]}
            answers.append(httpx.post(f"{url}/v1/chat/completions", timeout=90, headers={"authorization": f"Bearer {key}"}, json=body))

        asking = threading.Thread(target=slow)
        asking.start()
        time.sleep(2)
        evicted = evict(pod)
        assert evicted.returncode == 0, evicted.stderr
        asking.join()
        assert answers and answers[0].status_code == 200 and "[DONE]" in answers[0].text, answers and answers[0].text
    kubectl("rollout", "status", f"deployment/{install['release']}-edge", "--timeout=3m")


def test_a_store_that_loses_its_pod_restarts_no_gateway(install, key):
    def restarts() -> dict[str, int]:
        return {name: p["status"]["containerStatuses"][0]["restartCount"] for name, p in gateways(install).items()}

    poll(lambda: both_ready(install), "two ready gateways")
    before = restarts()
    for store in ("postgres", "valkey"):
        kubectl("delete", "pod", f"{install['release']}-{store}-0")
        kubectl("rollout", "status", f"statefulset/{install['release']}-{store}", "--timeout=5m")
        poll(lambda: both_ready(install), f"the gateways ready again after {store}")
    assert restarts() == before
    install["forward"]()
    ask(install, key)


def connects(name: str, host: str, port: int, labels: str | None = None, namespace: str = NAMESPACE) -> bool:
    console, console_tag = tag_of("KAESO_TEST_CONSOLE_IMAGE", "kaeso-console:ci")
    run_args = ["run", name, f"--image={REGISTRY}/{console}:{console_tag}", "--image-pull-policy=Never", "--restart=Never"]
    kubectl(*run_args, *([f"--labels={labels}"] if labels else []), "--command", "--", "nc", "-z", "-w", "5", host, str(port), namespace=namespace)

    def finished() -> str | None:
        phase = kubectl("get", f"pod/{name}", "-o", "jsonpath={.status.phase}", namespace=namespace).stdout.strip()
        return phase if phase in ("Succeeded", "Failed") else None

    phase = poll(finished, f"{name} to finish")
    kubectl("delete", f"pod/{name}", "--wait=false", namespace=namespace)
    return phase == "Succeeded"


def test_only_the_gateway_and_the_migration_reach_the_bundled_stores(install):
    release = install["release"]

    def labels(component: str) -> str:
        return f"app.kubernetes.io/name=kaeso,app.kubernetes.io/instance={release},app.kubernetes.io/component={component}"

    for store, port in (("postgres", 5432), ("clickhouse", 8123), ("valkey", 6379)):
        host = f"{release}-{store}.{NAMESPACE}"
        assert connects(f"gateway-to-{store}", host, port, labels("gateway")), f"a gateway pod reaches {store}"
        migrates = store != "valkey"
        assert connects(f"migrate-to-{store}", host, port, labels("migrate")) == migrates, f"the migration reaches {store} only if it migrates it"
        assert not connects(f"other-to-{store}", host, port), f"a pod of anything else is kept from {store}"
        elsewhere = connects(f"elsewhere-to-{store}", host, port, labels("gateway"), STORES_NAMESPACE)
        assert not elsewhere, f"the gateway's labels in another namespace don't reach {store}"


def test_the_edge_opens_connections_only_to_the_gateway_and_the_console(install):
    """From an edge that serves, not from a new pod with its labels: kind's network plugin lets a pod it
    doesn't know yet connect anywhere, so one that dials as it starts can slip past its own policy."""
    release = install["release"]
    pod = poll(lambda: ready_pod(NAMESPACE, release, "edge"), "a ready edge")
    for name, host, port, reached in (
        ("gateway", f"{release}-gateway", 8080, True),
        ("console", f"{release}-console", 3000, True),
        ("metrics", f"{release}-gateway-metrics", 9100, False),
        ("mock", f"mock.{STORES_NAMESPACE}", 8080, False),
    ):
        dial = ["kubectl", "--namespace", NAMESPACE, "exec", pod, "--", "nc", "-z", "-w", "5", host, str(port)]
        r = subprocess.run(dial, capture_output=True, text=True)
        assert (r.returncode == 0) == reached, (name, r.stderr)
        assert reached or "command terminated with exit code 1" in r.stderr, f"nc didn't run: {r.stderr}"
        assert connects(f"any-to-{name}", host, port), f"{name} is there for other pods"


def test_the_edge_takes_the_clients_address_from_the_proxy_it_is_told_to_trust(install, key):
    """As behind a tunnel: here the port-forward, whose connections reach the edge from its own pod."""
    upgrade(install, "--set", "edge.trustedProxies=127.0.0.0/8", "--set", "edge.clientIpHeaders=CF-Connecting-IP")
    from_the_proxy = {"CF-Connecting-IP": "198.51.100.4", "X-Forwarded-For": f"{FORGED}, 198.51.100.4"}
    assert seen_through_the_edge(install, key, "kind-edge-tunnel", from_the_proxy) == "198.51.100.4"
    assert seen_through_the_edge(install, key, "kind-edge-other-header", {"X-Forwarded-For": FORGED}) == "127.0.0.1", "not the header it was told"


def generated(namespace: str, name: str) -> dict[str, str]:
    data = json.loads(kubectl("get", "secret", name, "-o", "json", namespace=namespace).stdout)["data"]
    return {k: base64.b64decode(v).decode() for k, v in data.items()}


def kinds(namespace: str, kind: str) -> set[str]:
    return set(kubectl("get", kind, "-o", "name", namespace=namespace).stdout.split())


def test_switching_one_store_to_your_own_keeps_the_others_data_and_secrets(install, key, own_stores):
    before = generated(NAMESPACE, "kaeso-generated")
    [earlier] = logs(install, limit=1)
    kubectl("create", "secret", "generic", "own-valkey", f"--from-literal=url={own_stores['valkey']}")
    install["values"] = [*install["values"], "--set", "bundled.valkey.enabled=false", "--set", "valkey.existingSecret=own-valkey"]
    upgrade(install)
    after = generated(NAMESPACE, "kaeso-generated")
    kept = ["master-keys", "postgres-password", "postgres-superuser-password", "clickhouse-password", "postgres-url", "clickhouse-url"]
    assert {k: after[k] for k in kept} == {k: before[k] for k in kept}, "the other stores' secrets stay as they were"
    assert after["valkey-password"] == before["valkey-password"], "kept for the volume, should Valkey be bundled again"
    assert kinds(NAMESPACE, "statefulsets") == {"statefulset.apps/kaeso-postgres", "statefulset.apps/kaeso-clickhouse"}

    # The key lives in the bundled PostgreSQL and the earlier requests in the bundled ClickHouse.
    ask(install, key, tag="kind-own-valkey")
    poll(lambda: logs(install, tag="kind-own-valkey"), "the new request in the request log", seconds=60)
    assert has_log(install, earlier["id"]), "the earlier requests stay beside it"

    def own_valkey_used() -> bool:
        size = kubectl("exec", "deployment/valkey", "--", "valkey-cli", "-a", "own-valkey", "--no-auth-warning", "dbsize", namespace=STORES_NAMESPACE)
        return int(size.stdout.strip() or 0) > 0

    poll(own_valkey_used, "the gateway writing to your own Valkey", seconds=60)


def test_an_upgrade_never_deletes_the_master_keys_and_none_makes_new_ones(install, key):
    def uid() -> str:
        return kubectl("get", "secret", "kaeso-generated", "-o", "jsonpath={.metadata.uid}").stdout

    before, held = uid(), generated(NAMESPACE, "kaeso-generated")
    upgrade(install)
    assert uid() == before, "the Secret was replaced, and Helm deletes one before it makes the next"

    # What an upgrade leaves that is stopped while it replaces the Secret to add a store's password.
    live = json.loads(kubectl("get", "secret", "kaeso-generated", "-o", "json").stdout)
    copy = {"apiVersion": "v1", "kind": "Secret", "metadata": {"name": "kaeso-generated-copy"}, "data": live["data"]}
    kubectl("apply", "-f", "-", input=json.dumps(copy))
    kubectl("delete", "secret", "kaeso-generated")
    upgrade(install)
    assert generated(NAMESPACE, "kaeso-generated") == held

    kubectl("delete", "secret", "kaeso-generated", "kaeso-generated-copy")
    with pytest.raises(AssertionError, match="with the master keys is gone"):
        upgrade(install)
    kubectl("apply", "-f", "-", input=json.dumps({**copy, "metadata": {"name": "kaeso-generated"}}))
    upgrade(install)
    ask(install, key)


def migration_hook(install) -> str:
    hooks = run("helm", "get", "hooks", install["release"], "--namespace", install["namespace"]).stdout
    [job] = [d for d in yaml.safe_load_all(hooks) if d and d["kind"] == "Job"]
    return job["metadata"]["annotations"]["helm.sh/hook"]


def test_a_store_bundled_again_finds_its_data(install, key):
    [earlier] = logs(install, limit=1)
    upgrade(install, "--set", "bundled.clickhouse.enabled=false")
    secret = generated(NAMESPACE, "kaeso-generated")
    assert secret["clickhouse-password"], "the password stays for the volume"
    assert "statefulset.apps/kaeso-clickhouse" not in kinds(NAMESPACE, "statefulsets")
    assert "persistentvolumeclaim/data-kaeso-clickhouse-0" in kinds(NAMESPACE, "persistentvolumeclaims")
    ask(install, key)

    upgrade(install)
    # ClickHouse's StatefulSet only exists once the upgrade applied it, so its migration runs after.
    assert migration_hook(install) == "post-install,post-upgrade"
    poll(lambda: has_log(install, earlier["id"]), "the earlier requests back in the request log", seconds=120)
    ask(install, key, tag="kind-bundled-again")
    poll(lambda: logs(install, tag="kind-bundled-again"), "a new request beside them", seconds=60)
    upgrade(install, "--set-string", f"gateway.podAnnotations.kaeso-test/upgraded={int(time.time())}")
    assert migration_hook(install) == "post-install,pre-upgrade", "with every bundled store in place, migrations run first again"


@pytest.fixture(scope="module")
def restricted(own_stores):
    port = free_port()
    run("kubectl", "create", "namespace", RESTRICTED)
    kubectl(
        "label", "namespace", RESTRICTED, "pod-security.kubernetes.io/enforce=restricted", "pod-security.kubernetes.io/warn=restricted",
        namespace=RESTRICTED,
    )
    kubectl(
        "create", "secret", "generic", "own-stores",
        f"--from-literal=postgres={own_stores['postgres']}", f"--from-literal=clickhouse={own_stores['clickhouse']}",
        namespace=RESTRICTED,
    )
    values = [
        *base_values(f"http://localhost:{port}"),
        "--set", "bundled.valkey.enabled=true",
        "--set", "postgres.existingSecret=own-stores", "--set", "postgres.key=postgres",
        "--set", "clickhouse.existingSecret=own-stores", "--set", "clickhouse.key=clickhouse",
        "--set", "gateway.replicaCount=1",
        "--set", "console.replicaCount=1",
        "--set", "edge.enabled=true",
        "--set", "edge.replicaCount=1",
        "--set", "networkPolicy.enabled=true",
        "--set", "migrations.serviceAccount.create=true",
    ]
    with following_the_migration(RESTRICTED) as migration:
        yield from installed("kaeso-mixed", RESTRICTED, values, migration)


def test_an_install_that_bundles_only_valkey_runs_under_the_restricted_pod_security_standard(restricted):
    assert "violate PodSecurity" not in restricted["warnings"], restricted["warnings"]
    assert kinds(RESTRICTED, "statefulsets") == {"statefulset.apps/kaeso-mixed-valkey"}
    assert set(generated(RESTRICTED, "kaeso-mixed-generated")) == {"master-keys", "valkey-password", "valkey-url"}
    assert "The bundled Valkey is for trying Kaeso out" in restricted["notes"]


def test_an_install_with_your_own_postgres_and_clickhouse_serves_and_records_a_request(restricted):
    key = set_up(restricted)
    ask(restricted, key)
    poll(lambda: logged(restricted) >= 1, "the request in your own ClickHouse", seconds=60)


def test_the_migration_runs_first_as_an_account_of_its_own(restricted):
    migration = restricted["migration"]
    assert {p["spec"]["serviceAccountName"] for p in migration.pods.values()} == {"kaeso-mixed-migrate"}
    assert "serviceaccount/kaeso-mixed-migrate" not in kinds(RESTRICTED, "serviceaccounts"), "it left with the Job"


# The image makes the database on its first start only, which it knows by the server's own folder. A
# pod stopped after the server made that and before the image made the database never gets one from it.
INTERRUPTED_START = """
apiVersion: v1
kind: PersistentVolumeClaim
metadata:
  name: data-kaeso-early-clickhouse-0
spec:
  accessModes: [ReadWriteOnce]
  resources: {requests: {storage: 1Gi}}
---
apiVersion: v1
kind: Pod
metadata:
  name: interrupted
spec:
  restartPolicy: Never
  containers:
    - name: clickhouse
      image: %(image)s
      command:
        - sh
        - -c
        - |
          clickhouse-server --config-file=/etc/clickhouse-server/config.xml &
          until [ -d /var/lib/clickhouse/data ]; do sleep 0.1; done
          kill -KILL $!
      volumeMounts:
        - {name: data, mountPath: /var/lib/clickhouse}
  volumes:
    - name: data
      persistentVolumeClaim: {claimName: data-kaeso-early-clickhouse-0}
"""


@pytest.fixture(scope="module")
def interrupted(own_stores):
    port = free_port()
    run("kubectl", "create", "namespace", INTERRUPTED)
    image = yaml.safe_load((CHART / "values.yaml").read_text())["bundled"]["clickhouse"]["image"]
    kubectl("apply", "-f", "-", namespace=INTERRUPTED, input=INTERRUPTED_START % {"image": image})
    kubectl("wait", "--for=jsonpath={.status.phase}=Succeeded", "pod/interrupted", "--timeout=180s", namespace=INTERRUPTED)
    kubectl("delete", "pod/interrupted", namespace=INTERRUPTED)
    values = [
        *base_values(f"http://localhost:{port}"),
        "--set", "bundled.enabled=true",
        "--set", "gateway.replicaCount=1",
        "--set", "console.replicaCount=1",
    ]
    # Without --wait, Helm starts the migration beside the stores instead of after they are ready.
    with following_the_migration(INTERRUPTED) as migration:
        yield from installed("kaeso-early", INTERRUPTED, values, migration, wait=False)


def test_a_migration_that_starts_before_the_stores_finishes_and_makes_the_database(interrupted):
    said = "\n".join(interrupted["migration"].logs.values())
    server = kubectl("logs", "statefulset/kaeso-early-clickhouse", namespace=INTERRUPTED).stdout
    assert "Skipping initialization" in server, "the image took the volume for one with a database"
    [pod] = interrupted["migration"].pods.values()
    assert [c["restartCount"] for c in pod["status"]["containerStatuses"]] == [0], said
    assert "is not reachable yet; retrying" in said, "it was there before the stores"
    assert "usage spool" not in said and "names no setting" not in said, said
    password = generated(INTERRUPTED, "kaeso-early-generated")["clickhouse-password"]

    def ask_clickhouse(sql: str) -> str:
        client = ["clickhouse-client", "--user", "kaeso", "--password", password, "--query", sql]
        return kubectl("exec", "statefulset/kaeso-early-clickhouse", "--", *client, namespace=INTERRUPTED).stdout

    assert ask_clickhouse("SELECT count() > 0 FROM kaeso.kaeso_migrations").strip() == "1"
    assert "ACCESS MANAGEMENT" not in ask_clickhouse("SHOW GRANTS"), "the user manages no users or rights"


def test_an_install_after_an_interrupted_first_start_serves_and_records_a_request(interrupted):
    key = set_up(interrupted)
    ask(interrupted, key)
    poll(lambda: logged(interrupted) >= 1, "the request in the bundled ClickHouse", seconds=60)
    log = kubectl("logs", "deployment/kaeso-early-gateway", namespace=INTERRUPTED).stdout
    assert "names no setting" not in log, log
