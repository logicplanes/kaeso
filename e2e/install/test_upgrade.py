import hashlib
import json
import os
import shutil
import subprocess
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
OLD_NAME_NOTE = "note: `kaeso` is the old name of this command and still works for now; use `kaeso-gateway` instead"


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
    gateway: str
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
        released = run("config", "--images", capture_output=True).stdout.split()
        gateway = next(i for i in released if "kaeso-gateway" in i)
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
        post(f"{base}/models", {"provider": "openai", "model_id": "gpt-4o"})
        client = openai.OpenAI(base_url=f"{url}/v1", api_key=post(f"{base}/keys", {"name": "first"})["secret"], max_retries=0)
        client.chat.completions.create(model="gpt-4o", messages=[{"role": "user", "content": "Hello"}])
        yield Release(install, http, client, f"/platform/v1{base}", gateway, use)
    finally:
        subprocess.run(["docker", "compose", "-p", project, "logs", "--no-color"], cwd=work, env=without_overrides, stdout=open(work / "compose.log", "w"))
        subprocess.run(["docker", "compose", "-p", project, "down", "-v", "--remove-orphans"], cwd=work, env=without_overrides, check=False)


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


@pytest.fixture(scope="module")
def monkeypatch_module():
    patch = pytest.MonkeyPatch()
    yield patch
    patch.undo()


@pytest.fixture(scope="module", params=[by_hand, with_the_updater], ids=["by hand", "with the updater"])
def upgraded(request, tmp_path_factory, monkeypatch_module):
    project = f"kaeso-upgrade-test-{request.param_index}"
    with a_release(project, tmp_path_factory.mktemp("upgrade"), monkeypatch_module) as release:
        started = datetime.now(timezone.utc).isoformat()
        this_build_written(release)
        request.param(release)
        yield release, health_events(release, project, started)


@pytest.fixture(scope="module")
def rolled_back(tmp_path_factory, monkeypatch_module):
    """The updater's way back from a switch that failed before the new gateway started: the previous compose.yaml
    goes back, then stop and up, as `apply_roll_back` runs them."""
    project = "kaeso-upgrade-test-back"
    with a_release(project, tmp_path_factory.mktemp("rollback"), monkeypatch_module) as release:
        started = datetime.now(timezone.utc).isoformat()
        this_build_written(release)
        runner(release.install, ("pull",), ("stop",))
        work = release.install.work
        shutil.copy(work / "compose.yaml.previous", work / "compose.yaml")
        release.use("compose.yaml:compose.release.yaml")
        runner(release.install, ("stop",), ("up", "300"))
        yield release, health_events(release, project, started)


def no_service_unhealthy(install: Install, events: list[str]) -> None:
    assert [e for e in events if not e.endswith("health_status: healthy")] == []
    listed = install.run("ps", "--all", "--format", "json", capture_output=True).stdout
    states = {s["Name"]: (s["State"], s["Health"], s["ExitCode"]) for s in map(json.loads, listed.splitlines())}
    wrong = {name: state for name, state in states.items() if state not in (("running", "healthy", 0), ("running", "", 0), ("exited", "", 0))}
    assert wrong == {}


def gateways(install: Install) -> list[dict]:
    ids = install.run("ps", "--quiet", "gateway", capture_output=True).stdout.split()
    assert len(ids) == 2
    return json.loads(subprocess.check_output(["docker", "inspect", *ids], text=True))


def in_gateway(install: Install, *command: str) -> subprocess.CompletedProcess:
    return install.run("exec", "-T", "gateway", *command, check=False, capture_output=True)


def still_works(release: Release, requests: int) -> None:
    assert release.http.get("/platform/v1/auth/session").status_code == 200
    reply = release.client.chat.completions.create(model="gpt-4o", messages=[{"role": "user", "content": "Hello"}])
    assert reply.choices[0].message.content
    poll(
        lambda: len(release.http.get(f"{release.base}/logs").json().get("data", [])) == requests,
        f"the {requests} requests in the log",
        seconds=30,
        explain=lambda: recent_logs(release.install, "gateway", "clickhouse"),
    )


def test_no_service_turns_unhealthy_while_the_release_is_replaced_by_this_build(upgraded):
    release, events = upgraded
    no_service_unhealthy(release.install, events)


def test_the_kaeso_services_run_this_build_with_the_gateways_command_and_health_check_from_its_image(upgraded):
    install = upgraded[0].install
    for service in KAESO_SERVICES:
        ids = install.run("ps", "--quiet", service, capture_output=True).stdout.split()
        assert ids, service
        images = subprocess.check_output(["docker", "inspect", "--format", "{{.Image}}", *ids], text=True).split()
        variable = "KAESO_TEST_GATEWAY_IMAGE" if service == "gateway" else "KAESO_TEST_CONSOLE_IMAGE"
        assert set(images) == {install.env[variable]}, service
    for gateway in gateways(install):
        assert gateway["Config"]["Entrypoint"] == ["/usr/local/bin/kaeso-gateway"]
        assert gateway["Config"]["Healthcheck"]["Test"] == ["CMD", "/usr/local/bin/kaeso-gateway", "healthcheck"]


def test_the_old_name_still_runs_the_gateways_commands_with_a_note(upgraded):
    install = upgraded[0].install
    new = in_gateway(install, "kaeso-gateway", "user", "list")
    old = in_gateway(install, "kaeso", "user", "list")
    assert new.returncode == 0 and old.returncode == 0, old.stderr
    assert "owner@example.com" in new.stdout
    accounts = lambda out: [line for line in out.splitlines() if line.startswith(("EMAIL\t", "owner@example.com\t"))]
    assert accounts(old.stdout) == accounts(new.stdout) != [], "the same table on standard output"
    assert OLD_NAME_NOTE in old.stderr and OLD_NAME_NOTE not in new.stderr
    healthcheck = in_gateway(install, "/usr/local/bin/kaeso", "healthcheck")
    assert healthcheck.returncode == 0, "a health check of an operator's own that names the old path passes"
    assert OLD_NAME_NOTE in healthcheck.stderr


def test_the_session_the_key_and_the_logged_request_of_the_release_still_work(upgraded):
    still_works(upgraded[0], requests=2)


def test_going_back_to_the_release_keeps_every_service_healthy(rolled_back):
    release, events = rolled_back
    no_service_unhealthy(release.install, events)


def test_going_back_runs_the_release_with_its_own_command_and_health_check(rolled_back):
    release = rolled_back[0]
    expected = json.loads(subprocess.check_output(["docker", "image", "inspect", release.gateway], text=True))[0]
    for gateway in gateways(release.install):
        assert gateway["Image"] == expected["Id"]
        assert gateway["Config"]["Entrypoint"] == expected["Config"]["Entrypoint"]
        assert gateway["Config"]["Healthcheck"]["Test"] == expected["Config"]["Healthcheck"]["Test"]
    listed = in_gateway(release.install, "kaeso", "user", "list")
    assert listed.returncode == 0 and "owner@example.com" in listed.stdout, listed.stderr


def test_after_going_back_the_session_the_key_and_the_logged_request_still_work(rolled_back):
    still_works(rolled_back[0], requests=2)
