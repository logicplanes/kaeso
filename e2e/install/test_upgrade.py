import hashlib
import json
import os
import shutil
import subprocess
import time
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from datetime import datetime, timezone
from pathlib import Path
from typing import Callable, NamedTuple

import httpx
import openai
import pytest

from test_install import ROOT, SETUP_LINK, Install, as_runner, built, free_port, image, image_id, poll, recent_logs

RELEASES = "https://github.com/logicplanes/kaeso/releases/download"
KAESO_SERVICES = ("gateway", "console", "caddy")


def last_release() -> str:
    if os.environ.get("KAESO_TEST_UPGRADE_FROM"):
        return os.environ["KAESO_TEST_UPGRADE_FROM"]
    headers = {"accept": "application/vnd.github+json"}
    if os.environ.get("GITHUB_TOKEN"):
        headers["authorization"] = f"Bearer {os.environ['GITHUB_TOKEN']}"
    listed = httpx.get("https://api.github.com/repos/logicplanes/kaeso/releases?per_page=5", headers=headers, timeout=30)
    assert listed.status_code == 200, listed.text
    return next(r["tag_name"] for r in listed.json() if not r["draft"])


def released_compose(tag: str) -> bytes:
    def download(name: str) -> bytes:
        r = httpx.get(f"{RELEASES}/{tag}/{name}", follow_redirects=True, timeout=60)
        assert r.status_code == 200, f"{tag}/{name}: {r.status_code}"
        return r.content

    compose = download("compose.yaml")
    assert hashlib.sha256(compose).hexdigest() == json.loads(download("release.json"))["compose"]["sha256"]
    return compose


class Release(NamedTuple):
    install: Install
    http: httpx.Client
    client: openai.OpenAI
    base: str
    released: dict[str, str]
    use: Callable[[str], None]


@contextmanager
def a_release(project: str, work: Path, monkeypatch_module):
    """The last release, started from its published compose.yaml, set up, with a key and one logged request."""
    monkeypatch_module.setattr("test_install.PROJECT", project)
    here = Path(__file__).parent
    (work / "compose.yaml").write_bytes(released_compose(last_release()))
    for name in ("compose.release.yaml", "compose.test.yaml"):
        shutil.copy(here / name, work / name)
    port = free_port()
    console = image_id(built("KAESO_TEST_CONSOLE_IMAGE", "console"))
    env = {
        "KAESO_DOMAIN": ":80",
        "KAESO_PUBLIC_URL": f"http://localhost:{port}",
        "KAESO_SMTP_FROM": '"Kaeso <kaeso@example.com>"',
        "POSTGRES_PASSWORD": os.urandom(16).hex(),
        "POSTGRES_SUPERUSER_PASSWORD": os.urandom(16).hex(),
        "CLICKHOUSE_PASSWORD": os.urandom(16).hex(),
        "VALKEY_PASSWORD": os.urandom(16).hex(),
        "KAESO_TEST_PORT": str(port),
        "KAESO_TEST_GATEWAY_IMAGE": image_id(image("KAESO_TEST_GATEWAY_IMAGE", "gateway")),
        "KAESO_TEST_MOCK_IMAGE": image_id(image("KAESO_TEST_MOCK_IMAGE", "mock")),
        "KAESO_TEST_CONSOLE_IMAGE": console,
        "KAESO_TEST_UPDATER_IMAGE": image_id(built("KAESO_TEST_UPDATER_IMAGE", "updater")),
        "KAESO_UPDATER_TOKEN": os.urandom(32).hex(),
        "COMPOSE_PROFILES": "updater",
        "KAESO_DIR": str(work),
        "GATEWAY_REPLICAS": "2",
    }
    without_overrides = {name: value for name, value in os.environ.items() if name not in env and name != "COMPOSE_FILE"}

    def use(files: str) -> None:
        (work / ".env").touch(mode=0o600)
        (work / ".env").write_text("".join(f"{name}={value}\n" for name, value in {**env, "COMPOSE_FILE": files}.items()))

    def run(*args: str, check: bool = True, **kwargs) -> subprocess.CompletedProcess:
        return subprocess.run(["docker", "compose", "-p", project, *args], cwd=work, check=check, text=True, env=without_overrides, **kwargs)

    url = f"http://localhost:{port}"
    install = Install(url, "", env, run, {}, work, console)
    try:
        use("compose.yaml:compose.release.yaml")
        run("pull", "--quiet", "gateway")
        listed = run("config", "--images", capture_output=True).stdout.split()
        released = {name: next(i for i in listed if f"kaeso-{name}:" in i) for name in ("gateway", "console")}
        gateway = released["gateway"]
        (work / "master-keys").write_text(subprocess.check_output(["docker", "run", "--rm", gateway, "master-key", "generate"], text=True))
        subprocess.run(
            ["docker", "run", "--rm", "--user", "0:0", "-v", f"{work}:/kaeso", "--entrypoint", "sh", console,
             "-c", "chown 65532:65532 /kaeso/master-keys && chmod 0400 /kaeso/master-keys"],
            check=True,
        )
        run("up", "-d", "--wait", "--wait-timeout", "300")
        printed = run("run", "--rm", "--no-deps", "-T", "gateway", "setup-link", capture_output=True).stdout
        http = httpx.Client(base_url=url, headers={"origin": url}, timeout=30)
        r = http.post(
            "/platform/v1/auth/setup",
            json={"token": SETUP_LINK.search(printed).group(1), "email": "owner@example.com", "name": "Owner",
                  "password": "correct horse battery", "org_name": "First org"},
        )
        assert r.status_code == 200, r.text

        def post(path: str, body: dict) -> dict:
            r = http.post(f"/platform/v1{path}", json=body)
            assert r.status_code in (200, 201), f"{path}: {r.status_code} {r.text}"
            return r.json()

        org = http.get("/platform/v1/auth/session").json()["memberships"][0]["org_id"]
        project_id = post(f"/orgs/{org}/projects", {"name": "First project"})["id"]
        base = f"/orgs/{org}/projects/{project_id}"
        post(f"/orgs/{org}/credentials", {"provider": "openai", "name": "OpenAI", "secret": "sk-test-install-openai"})
        post(f"{base}/models", {"provider": "openai", "model_id": "gpt-6-luna"})
        client = openai.OpenAI(base_url=f"{url}/v1", api_key=post(f"{base}/keys", {"name": "first"})["secret"], max_retries=0)
        client.chat.completions.create(model="gpt-6-luna", messages=[{"role": "user", "content": "Hello"}])
        # A gateway writes its request log about once a second, and one stopped in between can lose the rows it
        # was writing. The switch starts once the release has logged the request, so what the test checks is a
        # logged request outliving the switch.
        poll(
            lambda: len(logged(http, f"/platform/v1{base}")) == 1,
            "the request in the release's log",
            seconds=30,
            explain=lambda: what_was_logged(http, f"/platform/v1{base}", install),
        )
        yield Release(install, http, client, f"/platform/v1{base}", released, use)
    finally:
        subprocess.run(["docker", "compose", "-p", project, "logs", "--no-color"], cwd=work, env=without_overrides, stdout=open(work / "compose.log", "w"))
        subprocess.run(["docker", "compose", "-p", project, "down", "-v", "--remove-orphans"], cwd=work, env=without_overrides, check=False)


def logged(http: httpx.Client, base: str) -> list[str]:
    """The ids of the project's logged requests."""
    return [row["id"] for row in http.get(f"{base}/logs").json().get("data", [])]


def what_was_logged(http: httpx.Client, base: str, install: Install) -> str:
    return f"logged: {logged(http, base)}\n{recent_logs(install, 'gateway', 'clickhouse')}"


def this_build_written(release: Release) -> None:
    work = release.install.work
    shutil.copy(work / "compose.yaml", work / "compose.yaml.previous")
    shutil.copy(ROOT / "deploy" / "compose.yaml", work / "compose.yaml")
    release.use("compose.yaml:compose.test.yaml")


def health_events(release: Release, project: str, since: str) -> list[str]:
    return subprocess.check_output(
        ["docker", "events", "--since", since, "--until", datetime.now(timezone.utc).isoformat(),
         "--filter", f"label=com.docker.compose.project={project}", "--filter", "event=health_status",
         "--filter", "event=oom", "--format", "{{.Actor.Attributes.name}} {{.Action}}"],
        text=True,
    ).splitlines()


def runner(install: Install, *tasks: tuple[str, ...]) -> None:
    for task in tasks:
        ran = as_runner(install, *task)
        assert ran.returncode == 0, f"{task[0]}: {ran.stdout}{ran.stderr}"


def by_hand(release: Release) -> None:
    checked = release.install.run("run", "--rm", "--no-deps", "-T", "gateway", "config", "check", check=False, capture_output=True)
    assert checked.returncode == 0, checked.stdout + checked.stderr
    release.install.run("up", "-d", "--wait", "--wait-timeout", "300")


def with_the_updater(release: Release) -> None:
    runner(release.install, ("pull",), ("stop",), ("up", "300"), ("replace", "120"))


def back_to_the_release(release: Release) -> None:
    """The updater's way back from a switch that failed before the new gateway started: the previous compose.yaml
    goes back, then stop and up, as `apply_roll_back` runs them."""
    runner(release.install, ("pull",), ("stop",))
    work = release.install.work
    shutil.copy(work / "compose.yaml.previous", work / "compose.yaml")
    release.use("compose.yaml:compose.release.yaml")
    runner(release.install, ("stop",), ("up", "300"))


def order_of_events(project: str, since: str) -> list[str]:
    """What happened to the project's containers, as `service action`, in order."""
    listed = subprocess.check_output(
        ["docker", "events", "--since", since, "--until", datetime.now(timezone.utc).isoformat(),
         "--filter", f"label=com.docker.compose.project={project}", "--filter", "type=container",
         "--format", '{{index .Actor.Attributes "com.docker.compose.service"}} {{.Action}}'],
        text=True,
    )
    return listed.splitlines()


class Switched(NamedTuple):
    release: Release
    events: list[str]
    back: bool
    request: str
    order: list[str] | None

    @property
    def install(self) -> Install:
        return self.release.install

    def expected(self, name: str) -> str:
        if self.back:
            return self.release.released[name]
        return self.install.env["KAESO_TEST_GATEWAY_IMAGE" if name == "gateway" else "KAESO_TEST_CONSOLE_IMAGE"]


@pytest.fixture(scope="module")
def monkeypatch_module():
    patch = pytest.MonkeyPatch()
    yield patch
    patch.undo()


@pytest.fixture(
    scope="module",
    params=[by_hand, with_the_updater, back_to_the_release],
    ids=["by hand", "with the updater", "back to the release"],
)
def switched(request, tmp_path_factory, monkeypatch_module):
    project = f"kaeso-upgrade-test-{request.param_index}"
    with a_release(project, tmp_path_factory.mktemp("upgrade"), monkeypatch_module) as release:
        started = datetime.now(timezone.utc).isoformat()
        this_build_written(release)
        request.param(release)
        order = order_of_events(project, started) if request.param is with_the_updater else None
        how = request.param.__name__.replace("_", " ")
        yield Switched(release, health_events(release, project, started), request.param is back_to_the_release, how, order)


def in_gateway(install: Install, *command: str) -> subprocess.CompletedProcess:
    return install.run("exec", "-T", "gateway", *command, check=False, capture_output=True)


def inspect(*names: str) -> list[dict]:
    return json.loads(subprocess.check_output(["docker", "inspect", *names], text=True))


def test_no_service_turns_unhealthy_while_the_release_is_switched(switched):
    assert [e for e in switched.events if not e.endswith("health_status: healthy")] == []
    listed = switched.install.run("ps", "--all", "--format", "json", capture_output=True).stdout
    states = {s["Name"]: (s["State"], s["Health"], s["ExitCode"]) for s in map(json.loads, listed.splitlines())}
    wrong = {name: state for name, state in states.items() if state not in (("running", "healthy", 0), ("running", "", 0), ("exited", "", 0))}
    assert wrong == {}


def test_caddy_answers_until_the_new_gateways_run(switched):
    """Nothing else can say meanwhile that Kaeso is being updated, however long the gateway migrates."""
    if switched.order is None:
        return
    healthy = [i for i, event in enumerate(switched.order) if event == "gateway health_status: healthy"]
    gone = [i for i, event in enumerate(switched.order) if event == "caddy die"]
    assert len(healthy) >= 2 and gone, switched.order
    assert healthy[1] < gone[0], switched.order


def test_the_kaeso_services_run_the_expected_build_with_the_command_and_health_check_of_its_image(switched):
    for service in KAESO_SERVICES:
        ids = switched.install.run("ps", "--quiet", service, capture_output=True).stdout.split()
        assert ids, service
        [image] = inspect(switched.expected("gateway" if service == "gateway" else "console"))
        assert {c["Image"] for c in inspect(*ids)} == {image["Id"]}, service
    ids = switched.install.run("ps", "--quiet", "gateway", capture_output=True).stdout.split()
    assert len(ids) == 2
    [image] = inspect(switched.expected("gateway"))
    for gateway in inspect(*ids):
        assert gateway["Config"]["Entrypoint"] == image["Config"]["Entrypoint"]
        assert gateway["Config"]["Healthcheck"]["Test"] == image["Config"]["Healthcheck"]["Test"]
    if not switched.back:
        assert image["Config"]["Entrypoint"] == ["/usr/local/bin/kaeso-instance"]
        assert image["Config"]["Healthcheck"]["Test"] == ["CMD", "/usr/local/bin/kaeso-instance", "healthcheck"]


def test_the_gateway_answers_to_kaeso_instance_alone(switched):
    if switched.back:
        return
    listed = in_gateway(switched.install, "kaeso-instance", "user", "list")
    assert listed.returncode == 0 and "owner@example.com\t" in listed.stdout, listed.stderr
    assert listed.stderr == "", "nothing but the table"
    for gone in ("kaeso-gateway", "kaeso"):
        old = in_gateway(switched.install, gone, "user", "list")
        assert old.returncode != 0 and "owner@example.com" not in old.stdout, f"{gone} is no command of the image any more"


def test_the_session_the_key_and_the_logged_request_of_the_release_still_work(switched):
    release = switched.release
    assert release.http.get("/platform/v1/auth/session").status_code == 200
    reply = release.client.chat.completions.create(model="gpt-6-luna", messages=[{"role": "user", "content": "Hello"}])
    assert reply.choices[0].message.content
    poll(
        lambda: len(logged(release.http, release.base)) == 2,
        "the request from before the switch and the one after it in the log",
        seconds=30,
        explain=lambda: what_was_logged(release.http, release.base, release.install),
    )


def test_docker_compose_up_ends_well_when_a_gateway_finishes_a_long_request_meanwhile(switched):
    """docker-filter is replaced with the gateway, and docker-proxy, which is not, can't reach it for as long as the gateway
    takes to stop: more than the three checks after which it counts as unhealthy, and Compose gives up on such a one."""
    if switched.request != "by hand":
        return
    install, client = switched.install, switched.release.client
    before = {service: install.run("ps", "--quiet", service, capture_output=True).stdout.split() for service in ("docker-filter", "docker-proxy", "gateway")}
    streamed = []

    def stream() -> None:
        messages = [{"role": "user", "content": "[mock:slow=6000] Hello"}]
        for chunk in client.with_options(timeout=120).chat.completions.create(model="gpt-6-luna", messages=messages, stream=True):
            streamed.append(chunk)

    with ThreadPoolExecutor(1) as pool:
        long = pool.submit(stream)
        poll(lambda: streamed, "the stream to begin", seconds=40)
        started = time.monotonic()
        up = install.run(
            "up", "-d", "--wait", "--wait-timeout", "300", "--force-recreate", "docker-filter", "gateway", "updater", check=False, capture_output=True,
        )
        assert time.monotonic() - started > 30, "the request held the gateway back"
        assert up.returncode == 0, up.stdout + up.stderr
        long.exception()
    after = {service: install.run("ps", "--quiet", service, capture_output=True).stdout.split() for service in before}
    assert after["docker-proxy"] == before["docker-proxy"], "it was started again, not replaced"
    assert set(after["docker-filter"]).isdisjoint(before["docker-filter"]) and set(after["gateway"]).isdisjoint(before["gateway"])
    assert install.run("ps", "--quiet", "--status", "running", "updater", capture_output=True).stdout.strip()
