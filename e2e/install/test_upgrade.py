import hashlib
import json
import os
import shutil
import subprocess
from datetime import datetime, timezone
from pathlib import Path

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


def by_hand(install: Install) -> None:
    checked = install.run("run", "--rm", "--no-deps", "-T", "gateway", "config", "check", check=False, capture_output=True)
    assert checked.returncode == 0, checked.stdout + checked.stderr
    install.run("up", "-d", "--wait", "--wait-timeout", "300")


def with_the_updater(install: Install) -> None:
    for task in (("pull",), ("stop",), ("up", "300"), ("replace", "120")):
        ran = as_runner(install, *task)
        assert ran.returncode == 0, f"{task[0]}: {ran.stdout}{ran.stderr}"


@pytest.fixture(scope="module", params=[by_hand, with_the_updater], ids=["by hand", "with the updater"])
def upgraded(request, tmp_path_factory, monkeypatch_module):
    project = f"kaeso-upgrade-test-{request.param_index}"
    monkeypatch_module.setattr("test_install.PROJECT", project)
    work = tmp_path_factory.mktemp("upgrade")
    here = Path(__file__).parent
    (work / "compose.yaml").write_bytes(released_compose(last_release()))
    for name in ("compose.release.yaml", "compose.test.yaml"):
        shutil.copy(here / name, work / name)
    port = free_port()
    gateway = image_id(image("KAESO_TEST_GATEWAY_IMAGE", "gateway"))
    console = image_id(built("KAESO_TEST_CONSOLE_IMAGE", "console"))
    updater = image_id(built("KAESO_TEST_UPDATER_IMAGE", "updater"))
    env = {
        "KAESO_DOMAIN": ":80",
        "KAESO_PUBLIC_URL": f"http://localhost:{port}",
        "KAESO_SMTP_FROM": '"Kaeso <kaeso@example.com>"',
        "POSTGRES_PASSWORD": os.urandom(16).hex(),
        "POSTGRES_SUPERUSER_PASSWORD": os.urandom(16).hex(),
        "CLICKHOUSE_PASSWORD": os.urandom(16).hex(),
        "VALKEY_PASSWORD": os.urandom(16).hex(),
        "KAESO_TEST_PORT": str(port),
        "KAESO_TEST_GATEWAY_IMAGE": gateway,
        "KAESO_TEST_MOCK_IMAGE": image_id(image("KAESO_TEST_MOCK_IMAGE", "mock")),
        "KAESO_TEST_CONSOLE_IMAGE": console,
        "KAESO_TEST_UPDATER_IMAGE": updater,
        "KAESO_UPDATER_TOKEN": os.urandom(32).hex(),
        "COMPOSE_PROFILES": "updater",
        "KAESO_DIR": str(work),
        "GATEWAY_REPLICAS": "2",
    }
    without_overrides = {name: value for name, value in os.environ.items() if name not in env and name != "COMPOSE_FILE"}

    def write_env(files: str) -> None:
        (work / ".env").touch(mode=0o600)
        (work / ".env").write_text("".join(f"{name}={value}\n" for name, value in {**env, "COMPOSE_FILE": files}.items()))

    def run(*args: str, check: bool = True, **kwargs) -> subprocess.CompletedProcess:
        return subprocess.run(["docker", "compose", "-p", project, *args], cwd=work, check=check, text=True, env=without_overrides, **kwargs)

    url = f"http://localhost:{port}"
    install = Install(url, "", env, run, {}, work, console)
    try:
        write_env("compose.yaml:compose.release.yaml")
        run("pull", "--quiet", "gateway")
        released = run("config", "--images", capture_output=True).stdout.split()
        released_gateway = next(i for i in released if "kaeso-gateway" in i)
        (work / "master-keys").write_text(
            subprocess.check_output(["docker", "run", "--rm", released_gateway, "master-key", "generate"], text=True)
        )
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

        started = datetime.now(timezone.utc).isoformat()
        shutil.copy(work / "compose.yaml", work / "compose.yaml.previous")
        shutil.copy(ROOT / "deploy" / "compose.yaml", work / "compose.yaml")
        write_env("compose.yaml:compose.test.yaml")
        request.param(install)
        events = subprocess.check_output(
            ["docker", "events", "--since", started, "--until", datetime.now(timezone.utc).isoformat(),
             "--filter", f"label=com.docker.compose.project={project}", "--filter", "event=health_status",
             "--filter", "event=oom", "--format", "{{.Actor.Attributes.name}} {{.Action}}"],
            text=True,
        ).splitlines()
        yield install, http, client, f"/platform/v1{base}", events
    finally:
        subprocess.run(["docker", "compose", "-p", project, "logs", "--no-color"], cwd=work, env=without_overrides, stdout=open(work / "compose.log", "w"))
        subprocess.run(["docker", "compose", "-p", project, "down", "-v", "--remove-orphans"], cwd=work, env=without_overrides, check=False)


@pytest.fixture(scope="module")
def monkeypatch_module():
    patch = pytest.MonkeyPatch()
    yield patch
    patch.undo()


def test_no_service_turns_unhealthy_while_the_release_is_replaced_by_this_build(upgraded):
    install, _, _, _, events = upgraded
    assert [e for e in events if not e.endswith("health_status: healthy")] == []
    listed = install.run("ps", "--all", "--format", "json", capture_output=True).stdout
    states = {s["Name"]: (s["State"], s["Health"], s["ExitCode"]) for s in map(json.loads, listed.splitlines())}
    wrong = {name: state for name, state in states.items() if state not in (("running", "healthy", 0), ("running", "", 0), ("exited", "", 0))}
    assert wrong == {}


def test_the_kaeso_services_run_this_build_under_the_gateways_new_name(upgraded):
    install = upgraded[0]
    for service in KAESO_SERVICES:
        ids = install.run("ps", "--quiet", service, capture_output=True).stdout.split()
        assert ids, service
        images = subprocess.check_output(["docker", "inspect", "--format", "{{.Image}}", *ids], text=True).split()
        variable = "KAESO_TEST_GATEWAY_IMAGE" if service == "gateway" else "KAESO_TEST_CONSOLE_IMAGE"
        assert set(images) == {install.env[variable]}, service
    assert len(install.run("ps", "--quiet", "gateway", capture_output=True).stdout.split()) == 2
    listed = install.run("exec", "-T", "gateway", "kaeso-gateway", "user", "list", capture_output=True).stdout
    assert "owner@example.com" in listed
    gone = install.run("exec", "-T", "gateway", "kaeso", "setup-link", check=False, capture_output=True)
    assert gone.returncode != 0


def test_the_session_the_key_and_the_logged_request_of_the_release_still_work(upgraded):
    install, http, client, base, _ = upgraded
    assert http.get("/platform/v1/auth/session").status_code == 200
    reply = client.chat.completions.create(model="gpt-4o", messages=[{"role": "user", "content": "Hello"}])
    assert reply.choices[0].message.content
    poll(
        lambda: len(http.get(f"{base}/logs").json().get("data", [])) == 2,
        "the request from before the upgrade and the one after it in the log",
        seconds=30,
        explain=lambda: recent_logs(install, "gateway", "clickhouse"),
    )
