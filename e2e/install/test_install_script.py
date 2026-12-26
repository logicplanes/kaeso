import json
import os
import re
import shutil
import signal
import ssl
import stat
import subprocess
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import NamedTuple

import httpx
import pytest

from test_install import ROOT, built, free_port, image, poll

PROJECT = "kaeso-install-script-test"
SCRIPT = ROOT / "deploy" / "install.sh"


@pytest.fixture(scope="module")
def installed(tmp_path_factory):
    work = tmp_path_factory.mktemp("script") / "kaeso"
    work.mkdir()
    shutil.copy(Path(__file__).with_name("compose.test.yaml"), work / "compose.test.yaml")
    port = free_port()
    env = {
        **os.environ,
        "COMPOSE_PROJECT_NAME": PROJECT,
        "COMPOSE_FILE": "compose.yaml:compose.test.yaml",
        "KAESO_COMPOSE_URL": (ROOT / "deploy" / "compose.yaml").as_uri(),
        "KAESO_TEST_PORT": str(port),
        "KAESO_TEST_GATEWAY_IMAGE": image("KAESO_TEST_GATEWAY_IMAGE", "gateway"),
        "KAESO_TEST_MOCK_IMAGE": image("KAESO_TEST_MOCK_IMAGE", "mock"),
        "KAESO_TEST_CONSOLE_IMAGE": built("KAESO_TEST_CONSOLE_IMAGE", "console"),
        "KAESO_TEST_UPDATER_IMAGE": built("KAESO_TEST_UPDATER_IMAGE", "updater"),
    }

    releases: dict[str, str] = {}
    command = ["sh", "-s", "--", "--dir", str(work), "--domain", ":80", "--public-url", f"http://localhost:{port}"]

    def install(output: Path | None = None) -> subprocess.CompletedProcess:
        with SCRIPT.open() as script:
            if output is None:
                return subprocess.run(command, stdin=script, env={**env, **releases}, capture_output=True, text=True, timeout=600)
            with output.open("w") as out:
                return subprocess.run(command, stdin=script, env=env, stdout=out, stderr=out, text=True, timeout=600)

    install.releases = releases
    install.env = env

    try:
        first = install()
        assert first.returncode == 0, first.stdout + first.stderr
        yield work, first, install, f"http://localhost:{port}"
    finally:
        compose = ["docker", "compose", "-p", PROJECT, "-f", "compose.yaml", "-f", "compose.test.yaml"]
        subprocess.run([*compose, "down", "-v", "--remove-orphans"], cwd=work, env=env, check=False)


def test_one_command_installs_kaeso_and_prints_the_setup_link(installed):
    work, first, _, url = installed
    assert re.search(r"/setup#token=\S+", first.stdout), first.stdout
    assert httpx.get(f"{url}/healthz", timeout=10).text == "ok"

    settings = dict(line.split("=", 1) for line in (work / ".env").read_text().splitlines())
    assert settings["KAESO_DOMAIN"] == ":80"
    # The gateway starts from what the installer wrote: compose.test.yaml sets no address.
    assert settings["KAESO_PUBLIC_URL"] == url
    assert settings["KAESO_SMTP_FROM"] == '"Kaeso <kaeso@localhost>"'
    assert settings["KAESO_MAIL_TRANSPORT"] == "log"
    assert settings["KAESO_SEARCH_ENGINES"] == "false", "the line to change is in .env from the start"
    assert httpx.get(f"{url}/robots.txt", timeout=10).text == "User-agent: *\nDisallow: /\n"
    for path in ["/sign-in", "/platform/v1/auth/methods"]:
        assert httpx.get(f"{url}{path}", timeout=10).headers["x-robots-tag"] == "noindex, nofollow", path
    passwords = [settings[name] for name in ("POSTGRES_PASSWORD", "POSTGRES_SUPERUSER_PASSWORD", "CLICKHOUSE_PASSWORD", "VALKEY_PASSWORD")]
    assert all(re.fullmatch(r"[0-9a-f]{48}", password) for password in passwords)
    assert len(set(passwords)) == 4

    assert settings["COMPOSE_PROFILES"] == "updater"
    assert settings["KAESO_DIR"] == str(work.resolve())
    assert re.fullmatch(r"[0-9a-f]{96}", settings["KAESO_UPDATER_TOKEN"])
    health = subprocess.run(
        ["docker", "compose", "-p", PROJECT, "ps", "--format", "{{.Service}} {{.Health}}", "updater", "docker-proxy", "docker-filter"],
        cwd=work, capture_output=True, text=True, check=True,
    ).stdout.split("\n")
    assert sorted(line for line in health if line) == ["docker-filter healthy", "docker-proxy healthy", "updater healthy"], "the updater can install releases at once"

    assert stat.S_IMODE((work / ".env").stat().st_mode) == 0o600
    keys = (work / "master-keys").stat()
    if sys.platform == "darwin":
        assert (stat.S_IMODE(keys.st_mode), keys.st_uid) == (0o400, os.getuid()), "Docker Desktop and Colima read it as you"
    else:
        assert (stat.S_IMODE(keys.st_mode), keys.st_uid) == (0o440, 65532), "the gateway reads the master key as user 65532"
        assert keys.st_gid == os.getgid(), "and you can still copy it for your backups"


def test_running_it_again_keeps_the_settings_and_the_master_key(installed):
    work, _, install, url = installed
    before = {name: (work / name).read_bytes() for name in (".env", "compose.yaml")}
    again = install()
    assert again.returncode == 0, again.stdout + again.stderr
    assert {name: (work / name).read_bytes() for name in before} == before
    assert httpx.get(f"{url}/healthz", timeout=10).text == "ok"


def updater_of(work: Path) -> dict:
    listed = subprocess.run(
        ["docker", "compose", "-p", PROJECT, "ps", "--all", "--format", "json", "updater"], cwd=work, capture_output=True, text=True, check=True,
    ).stdout
    return json.loads(listed)


def in_the_updaters_files(script: str, console: str, given: str = "") -> str:
    """Runs a script beside the updater, as its user, with its record and the maintenance flag."""
    return subprocess.run(
        ["docker", "run", "--rm", "-i", "--user", "65532:65532", "--network", "none", "-v", f"{PROJECT}_updater:/state",
         "-v", f"{PROJECT}_maintenance:/maintenance", "--entrypoint", "sh", console, "-c", script],
        input=given, capture_output=True, text=True, check=True,
    ).stdout


def write_record(state: str, console: str, **more: str | bool) -> None:
    in_the_updaters_files("cat >/state/job.json", console, record(state, **more))


def test_the_installer_waits_for_an_update_of_the_running_updater(installed, tmp_path):
    work, _, install, url = installed
    console = built("KAESO_TEST_CONSOLE_IMAGE", "console")
    write_record("running", console)
    before = updater_of(work)["ID"]
    output = tmp_path / "output"
    with ThreadPoolExecutor(1) as pool:
        again = pool.submit(install, output)
        try:
            poll(lambda: again.done() or (output.exists() and "Updater: updating the database" in output.read_text()), "the installer waiting")
            assert not again.done(), output.read_text()
            assert updater_of(work)["State"] == "running", "it isn't stopped in the middle of its update"
        finally:
            write_record("rolled_back", console)
        assert again.result().returncode == 0, output.read_text()
    assert "The updater's update to Kaeso 40.7.0 didn't end well" in output.read_text()
    after = updater_of(work)
    assert (after["ID"], after["State"], after["Health"]) == (before, "running", "healthy"), "stopped and started, not replaced"
    assert httpx.get(f"{url}/healthz", timeout=10).text == "ok"


def test_an_updater_that_died_in_an_update_ends_it_before_the_installer_goes_on(installed):
    work, _, install, url = installed
    console = built("KAESO_TEST_CONSOLE_IMAGE", "console")
    write_record("running", console)
    in_the_updaters_files("echo '{\"state\":\"updating\",\"step\":\"migrating\"}' >/maintenance/active", console)
    subprocess.run(["docker", "stop", updater_of(work)["ID"]], check=True, capture_output=True)
    assert httpx.get(f"{url}/healthz", timeout=10).status_code == 503, "Caddy answers that Kaeso is being updated"
    again = install()
    assert again.returncode == 0, again.stdout + again.stderr
    assert "starting it again, so it finishes or undoes that" in again.stderr
    assert "set aside" not in again.stderr
    assert json.loads(in_the_updaters_files("cat /state/job.json", console))["job"]["state"] != "running"
    assert (updater_of(work)["State"], updater_of(work)["Health"]) == ("running", "healthy")
    assert httpx.get(f"{url}/healthz", timeout=10).text == "ok"


def test_an_install_taken_down_in_an_update_starts_without_it(installed):
    work, _, install, url = installed
    console = built("KAESO_TEST_CONSOLE_IMAGE", "console")
    write_record("running", console, step="downloading", applying="written")
    mine = (work / "compose.yaml").read_text()
    in_the_updaters_files("cat >/state/compose.yaml.previous && touch /maintenance/active", console, mine)
    subprocess.run(["docker", "compose", "-p", PROJECT, "down"], cwd=work, check=True, capture_output=True)
    (work / "compose.yaml").write_text(mine + "# written by the update\n")
    again = install()
    assert again.returncode == 0, again.stdout + again.stderr
    assert (work / "compose.yaml").read_text() == mine, "the update had started none of its services"
    assert in_the_updaters_files("ls /state /maintenance", console).split() == ["/maintenance:", "/state:", "compose.yaml.previous", "job.json"]
    kept = json.loads(in_the_updaters_files("cat /state/job.json", console))["job"]
    assert (kept["state"], kept["reason"], kept["set_aside"]) == ("failed", "interrupted", True)
    assert httpx.get(f"{url}/healthz", timeout=10).text == "ok"


def test_the_installer_repairs_an_install_the_updater_and_compose_switched_at_once(installed):
    """What was left when both replaced the console: Compose's new container under its interim name, never started, the
    updater's old one, and a docker-proxy without docker-filter."""
    work, _, install, url = installed
    console = f"{PROJECT}-console-1"
    labels = json.loads(subprocess.check_output(["docker", "inspect", "--format", "{{json .Config.Labels}}", console], text=True))
    image_of = subprocess.check_output(["docker", "inspect", "--format", "{{.Config.Image}}", console], text=True).strip()
    left = [f"499506a0bbcd_{console}", f"{console}-previous"]
    try:
        for name in left:
            marks = [part for key, value in labels.items() for part in ("--label", f"{key}={value}")]
            subprocess.run(["docker", "create", "--name", name, *marks, image_of], check=True, capture_output=True)
        subprocess.run(["docker", "stop", f"{PROJECT}-docker-filter-1"], check=True, capture_output=True)
        again = install()
        assert again.returncode == 0, again.stdout + again.stderr
        for name in left:
            assert f"Removing {name}, which an update that broke off left behind." in again.stderr
    finally:
        subprocess.run(["docker", "rm", "-f", *left], check=False, capture_output=True)
    listed = subprocess.run(
        ["docker", "compose", "-p", PROJECT, "ps", "--all", "--format", "{{.Name}} {{.Health}}", "console", "docker-proxy", "docker-filter", "updater"],
        cwd=work, capture_output=True, text=True, check=True,
    ).stdout.split("\n")
    assert sorted(line for line in listed if line) == [f"{PROJECT}-{name}-1 healthy" for name in ("console", "docker-filter", "docker-proxy", "updater")]
    assert httpx.get(f"{url}/healthz", timeout=10).text == "ok"


def test_a_plain_compose_up_in_the_middle_of_a_switch_is_repaired(installed):
    """The updater has put the gateway aside and created the new one, whose image differs from the one compose.yaml
    names. Compose keeps the container that fits the file and removes the new one, which the updater counts on."""
    work, _, install, url = installed
    gateway = f"{PROJECT}-gateway-1"
    described = json.loads(subprocess.check_output(["docker", "inspect", gateway], text=True))[0]
    labels = {**described["Config"]["Labels"], "com.docker.compose.image": f"sha256:{'0' * 64}"}
    marks = [part for key, value in labels.items() for part in ("--label", f"{key}={value}")]
    for command in (["stop", gateway], ["rename", gateway, f"{gateway}-previous"]):
        subprocess.run(["docker", *command], check=True, capture_output=True)
    new = subprocess.check_output(["docker", "create", "--name", gateway, *marks, described["Config"]["Image"]], text=True).strip()

    by_hand = subprocess.run(["docker", "compose", "up", "-d"], cwd=work, env=install.env, capture_output=True, text=True, timeout=300)
    # Compose up to 5.5 starts it again, too.
    kept = json.loads(subprocess.check_output(["docker", "inspect", f"{gateway}-previous"], text=True))
    assert kept[0]["Id"] == described["Id"], by_hand.stderr
    assert subprocess.run(["docker", "inspect", new], capture_output=True).returncode != 0, "Compose removed the new one"

    again = install()
    assert again.returncode == 0, again.stdout + again.stderr
    assert f"Renaming {gateway}-previous to {gateway}, which an update that broke off didn't get to." in again.stderr
    listed = subprocess.check_output(["docker", "ps", "--all", "--filter", f"name={gateway}", "--format", "{{.Names}} {{.State}}"], text=True)
    assert listed.split("\n")[:-1] == [f"{gateway} running"]
    assert httpx.get(f"{url}/platform/v1/auth/methods", timeout=10).status_code == 200


def test_the_flag_an_update_left_up_goes_and_kaeso_answers(installed):
    _, _, install, url = installed
    console = built("KAESO_TEST_CONSOLE_IMAGE", "console")
    write_record("needs_attention", console, to="0.0.1")
    in_the_updaters_files("echo '{\"state\":\"updating\",\"step\":\"migrating\"}' >/maintenance/active", console)
    assert httpx.get(f"{url}/platform/v1/auth/methods", timeout=10).status_code == 503
    again = install()
    assert again.returncode == 0, again.stdout + again.stderr
    assert httpx.get(f"{url}/platform/v1/auth/methods", timeout=10).status_code == 200


@pytest.mark.parametrize("database", ["postgres", "clickhouse"])
def test_the_installer_reads_from_the_databases_that_a_newer_release_ran(database, installed, tmp_path):
    """compose.yaml names a release that knows fewer migrations than ran, no gateway serves, and the updater's record
    names the release after it."""
    work, _, install, url = installed
    console = built("KAESO_TEST_CONSOLE_IMAGE", "console")
    mine = (work / "compose.yaml").read_text()
    named = re.search(r"kaeso-gateway:([0-9A-Za-z.+-]+)", mine).group(1)
    everything = {"postgres": "99999999999999_all", "clickhouse": "9999_all"}
    knows(tmp_path, named, **{**everything, database: "0000_none"})
    release_dir(tmp_path, "99.0.0", mine.replace(named, "99.0.0"))
    knows(tmp_path, "99.0.0", **everything)
    write_record("rollback_failed", console, to="99.0.0", migrates=True)
    subprocess.run(["docker", "compose", "-p", PROJECT, "stop", "gateway"], cwd=work, check=True, capture_output=True)
    install.releases["KAESO_RELEASES_URL"] = (tmp_path / "releases").as_uri()
    try:
        again = install()
        assert again.returncode == 0, again.stdout + again.stderr
        assert f"Kaeso went on to 99.0.0 already, and {named} can't take over its data any more" in again.stderr
        assert "kaeso-gateway:99.0.0" in (work / "compose.yaml").read_text()
        assert httpx.get(f"{url}/platform/v1/auth/methods", timeout=10).status_code == 200
    finally:
        install.releases.clear()
        (work / "compose.yaml").write_text(mine)
        (work / "compose.yaml.previous").unlink(missing_ok=True)
        write_record("succeeded", console, to=named)


def test_it_refuses_an_unknown_option_before_touching_anything(tmp_path):
    with SCRIPT.open() as script:
        result = subprocess.run(
            ["sh", "-s", "--", "--dir", str(tmp_path / "kaeso"), "--port", "8080"],
            stdin=script, capture_output=True, text=True,
        )
    assert result.returncode == 1
    assert "Unknown option --port" in result.stderr
    assert not (tmp_path / "kaeso").exists()


def test_it_refuses_a_second_install_in_another_folder(installed, tmp_path):
    other = tmp_path / "elsewhere"
    with SCRIPT.open() as script:
        result = subprocess.run(
            ["sh", "-s", "--", "--dir", str(other), "--domain", ":80"],
            stdin=script, env={**os.environ, "COMPOSE_PROJECT_NAME": PROJECT}, capture_output=True, text=True, timeout=120,
        )
    assert result.returncode == 1, result.stdout + result.stderr
    assert f"Kaeso is already installed on this machine, in {installed[0].resolve()}" in result.stderr
    assert not other.exists(), "it leaves no folder behind"


def run_part(call: str, tmp_path: Path, env: dict[str, str] | None = None) -> subprocess.CompletedProcess:
    """Runs one of the installer's functions, without running the installer."""
    functions = SCRIPT.read_text().rsplit("main \"$@\"", 1)[0]
    return subprocess.run(
        ["sh", "-c", f"{functions}\n{call}"], cwd=tmp_path, env={**os.environ, **(env or {})}, capture_output=True, text=True,
    )


@pytest.mark.parametrize(
    ("typed", "domain"),
    [
        ("kaeso.example.com", "kaeso.example.com"),
        ("https://Kaeso.Example.com/", "kaeso.example.com"),
        ("http://kaeso.example.com/setup", "kaeso.example.com"),
        ("  localhost  ", "localhost"),
        ("203.0.113.7", "203.0.113.7"),
        (":80", ":80"),
        ("kaeso.example.com:8443", None),
        ("not a domain", None),
        ("-kaeso.example.com", None),
        ("kaeso..example.com", None),
        ("kaeso_example.com", None),
    ],
)
def test_a_typed_domain_is_cleaned_or_refused(typed, domain, tmp_path):
    result = run_part(f"clean_domain '{typed}'", tmp_path)
    assert (result.stdout.strip() if result.returncode == 0 else None) == domain


@pytest.mark.parametrize(
    ("typed", "url"),
    [
        ("https://kaeso.example.com", "https://kaeso.example.com"),
        ("https://Kaeso.Example.com/", "https://kaeso.example.com"),
        ("http://localhost:8080", "http://localhost:8080"),
        ("kaeso.example.com", None),
        ("https://kaeso.example.com/console", None),
        ("https://kaeso.example.com:80x", None),
        ("ftp://kaeso.example.com", None),
        ("https://", None),
    ],
)
def test_a_public_url_is_a_bare_origin(typed, url, tmp_path):
    result = run_part(f"clean_public_url '{typed}'", tmp_path)
    assert (result.stdout.strip() if result.returncode == 0 else None) == url


@pytest.mark.parametrize(
    ("domain", "given", "written"),
    [
        (":80", "", ["KAESO_PUBLIC_URL=http://localhost", 'KAESO_SMTP_FROM="Kaeso <kaeso@localhost>"']),
        (":8080", "", ["KAESO_PUBLIC_URL=http://localhost:8080", 'KAESO_SMTP_FROM="Kaeso <kaeso@localhost>"']),
        (":80", "https://kaeso.example.com", ["KAESO_PUBLIC_URL=https://kaeso.example.com", 'KAESO_SMTP_FROM="Kaeso <kaeso@kaeso.example.com>"']),
        ("kaeso.example.com", "", []),
        ("kaeso.example.com", "https://ai.example.com", ["KAESO_PUBLIC_URL=https://ai.example.com"]),
    ],
)
def test_a_port_as_the_domain_gets_an_address_and_a_sender(domain, given, written, tmp_path):
    (tmp_path / ".env").write_text(f"KAESO_DOMAIN={domain}\n")
    result = run_part(f"public_url='{given}'; public_address", tmp_path)
    assert result.returncode == 0, result.stderr
    assert (tmp_path / ".env").read_text().splitlines()[1:] == written
    again = run_part("public_url=''; public_address", tmp_path)
    assert again.returncode == 0, again.stderr
    assert (tmp_path / ".env").read_text().splitlines()[1:] == written, "a second run keeps them"


def stub(tmp_path: Path, name: str, body: str) -> dict[str, str]:
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir(exist_ok=True)
    (bin_dir / name).write_text(f"#!/bin/sh\n{body}\n")
    (bin_dir / name).chmod(0o755)
    return {"PATH": f"{bin_dir}:{os.environ['PATH']}"}


@pytest.mark.parametrize(
    ("used", "subnet"),
    [
        ("172.17.0.0/16", "172.30.83.0/24"),
        ("172.30.0.0/16 172.17.0.0/16", "172.31.83.0/24"),
        ("172.30.83.0/24 172.31.0.0/16", "10.83.30.0/24"),
        ("fd00::/64 172.30.83.0/24", "172.31.83.0/24"),
        ("172.16.0.0/12 10.0.0.0/8 192.168.0.0/16", None),
    ],
)
def test_the_edge_network_gets_a_range_no_other_docker_network_overlaps(used, subnet, tmp_path):
    env = stub(tmp_path, "docker", f'case "$*" in "network ls -q") echo bridge ;; *) echo "{used}" ;; esac')
    result = run_part("free_subnet", tmp_path, env)
    assert (result.stdout.strip() if result.returncode == 0 else None) == subnet


def test_a_localhost_install_moves_to_free_ports_when_80_and_443_are_taken(tmp_path):
    (tmp_path / ".env").write_text("KAESO_DOMAIN=localhost\n")
    env = stub(tmp_path, "curl", 'case "$*" in *:80/*|*:443/*|*:8443/*) exit 0 ;; *) exit 7 ;; esac')
    result = run_part("domain=localhost; free_ports", tmp_path, env)
    assert result.returncode == 0, result.stderr
    assert "Kaeso answers on https://localhost:9443" in result.stderr
    assert '"9080:80"' in (tmp_path / "compose.override.yaml").read_text()
    assert '"9443:443"' in (tmp_path / "compose.override.yaml").read_text()
    assert "KAESO_PUBLIC_URL=https://localhost:9443" in (tmp_path / ".env").read_text()


def test_a_domain_install_stops_when_port_80_is_taken(tmp_path):
    (tmp_path / ".env").write_text("KAESO_DOMAIN=kaeso.example.com\n")
    env = stub(tmp_path, "curl", 'case "$*" in *:80/*) exit 0 ;; *) exit 7 ;; esac')
    result = run_part("domain=kaeso.example.com; free_ports", tmp_path, env)
    assert result.returncode == 1
    assert "Port 80 on this machine is taken by another program" in result.stderr
    assert not (tmp_path / "compose.override.yaml").exists()


@pytest.mark.parametrize(
    ("network_exists", "written"),
    [(False, "EDGE_SUBNET=172.31.83.0/24"), (True, None)],
)
def test_an_install_that_never_started_moves_its_edge_network_off_a_taken_range(network_exists, written, tmp_path):
    (tmp_path / ".env").write_text("KAESO_DOMAIN=localhost\n")
    inspect = "exit 0" if network_exists else "exit 1"
    env = stub(
        tmp_path,
        "docker",
        f'case "$*" in "network inspect kaeso_edge") {inspect} ;; "network ls -q") echo bridge ;; *) echo "172.30.0.0/16" ;; esac',
    )
    result = run_part("pin_subnet kaeso", tmp_path, env)
    assert result.returncode == 0, result.stderr
    lines = (tmp_path / ".env").read_text().splitlines()
    assert [line for line in lines if line.startswith("EDGE_SUBNET=")] == ([written] if written else [])


def run_detached(call: str, tmp_path: Path, env: dict[str, str], stdout_tty: bool = False) -> tuple[int, str, str]:
    """Runs one of the installer's functions without a controlling terminal, so it can't ask, optionally writing to a terminal."""
    functions = SCRIPT.read_text().rsplit("main \"$@\"", 1)[0]
    full_env = {key: value for key, value in {**os.environ, **env}.items() if key != "SSH_CONNECTION" or "SSH_CONNECTION" in env}
    if not stdout_tty:
        result = subprocess.run(
            ["sh", "-c", f"{functions}\n{call}"], cwd=tmp_path, env=full_env, capture_output=True, text=True, start_new_session=True,
        )
        return result.returncode, result.stdout, result.stderr
    import pty

    leader, follower = pty.openpty()
    proc = subprocess.Popen(
        ["sh", "-c", f"{functions}\n{call}"], cwd=tmp_path, env=full_env, stdout=follower, stderr=subprocess.PIPE, text=True, start_new_session=True,
    )
    os.close(follower)
    output = b""
    while True:
        try:
            chunk = os.read(leader, 4096)
        except OSError:
            break
        if not chunk:
            break
        output += chunk
    os.close(leader)
    stderr = proc.stderr.read() if proc.stderr else ""
    return proc.wait(), output.decode(), stderr


def engine_stubs(tmp_path: Path, context: str, starter: str) -> dict[str, str]:
    """A stopped Docker engine on a Mac: docker info fails until the starter has run."""
    started = tmp_path / "started"
    env = stub(tmp_path, "uname", "echo Darwin")
    stub(tmp_path, "sleep", ":")
    stub(
        tmp_path,
        "docker",
        f'case "$*" in "context show") echo {context} ;; info*) [ -f "{started}" ] || {{ echo "Cannot connect to the Docker daemon" >&2; exit 1; }} ;; esac',
    )
    stub(tmp_path, starter, f'echo "$*" >> "{tmp_path}/calls"; touch "{started}"')
    return env


@pytest.mark.parametrize(
    ("context", "starter", "said", "called"),
    [
        ("orbstack", "orb", "Starting OrbStack", "start"),
        ("colima", "colima", "Starting Colima", "start"),
        ("colima-work", "colima", "Starting Colima", "start --profile work"),
        ("desktop-linux", "open", "Starting Docker Desktop", "-a Docker"),
    ],
)
def test_a_stopped_docker_engine_on_a_mac_is_started(context, starter, said, called, tmp_path):
    env = engine_stubs(tmp_path, context, starter)
    code, out, err = run_detached("start_docker", tmp_path, env)
    assert code == 0, err
    assert said in out
    assert (tmp_path / "calls").read_text().strip() == called


def test_an_engine_that_never_comes_up_lets_the_installer_explain(tmp_path):
    env = engine_stubs(tmp_path, "orbstack", "orb")
    stub(tmp_path, "orb", ":")
    code, out, _ = run_detached("start_docker", tmp_path, env)
    assert code == 1
    assert "Starting OrbStack" in out


def test_a_mac_without_a_known_engine_is_not_touched(tmp_path):
    env = stub(tmp_path, "uname", "echo Darwin")
    stub(tmp_path, "docker", 'case "$*" in "context show") echo default ;; *) exit 1 ;; esac')
    code, out, _ = run_detached(f'HOME="{tmp_path}"; PATH="{tmp_path}/bin:/usr/bin:/bin"; [ -d /Applications/Docker.app ] && exit 3; start_docker', tmp_path, env)
    if code == 3:
        pytest.skip("this Mac has Docker Desktop in /Applications")
    assert code == 1
    assert out == ""


@pytest.mark.parametrize(
    ("domain", "own"),
    [
        ("localhost", True),
        ("kaeso.localhost", True),
        ("kaeso.internal", True),
        ("printer.local", True),
        ("nas.home.arpa", True),
        (":80", True),
        ("203.0.113.7", True),
        ("kaeso.example.com", False),
        ("203-0-113-7.sslip.io", False),
    ],
)
def test_caddy_signs_its_own_certificate_only_for_local_names_and_addresses(domain, own, tmp_path):
    assert (run_part(f"own_certificate '{domain}'", tmp_path).returncode == 0) is own


def test_a_domain_without_a_dns_record_is_reported_before_installing(tmp_path):
    env = stub(tmp_path, "getent", "exit 2")
    code, _, err = run_detached("check_dns kaeso.example.com", tmp_path, env)
    assert code == 0
    assert "kaeso.example.com has no DNS record yet" in err


def test_a_domain_with_a_dns_record_and_localhost_pass_quietly(tmp_path):
    env = stub(tmp_path, "getent", '[ "$2" = kaeso.example.com ]')
    for domain in ("kaeso.example.com", "localhost"):
        code, _, err = run_detached(f"check_dns {domain}", tmp_path, env)
        assert (code, err) == (0, "")


@pytest.mark.parametrize(
    ("setting", "opened"),
    [("open_browser=yes", True), ("open_browser=no", False), ("open_browser=yes; SSH_CONNECTION='203.0.113.9 5000 203.0.113.7 22'", False)],
)
def test_the_setup_link_opens_in_the_browser_on_this_computer(setting, opened, tmp_path):
    env = stub(tmp_path, "uname", "echo Darwin")
    stub(tmp_path, "open", f'echo "$*" > "{tmp_path}/opened"')
    code, out, err = run_detached(f"{setting}; open_link 'https://localhost/setup#token=stp_1'", tmp_path, env, stdout_tty=True)
    assert code == 0, err
    assert (tmp_path / "opened").exists() is opened
    if opened:
        assert (tmp_path / "opened").read_text().strip() == "https://localhost/setup#token=stp_1"
        assert "It's open in your browser." in out


NOT_FOUND = 'echo \'OCI runtime exec failed: exec failed: unable to start container process: exec: "kaeso-instance": executable file not found in $PATH: unknown\' >&2; return 126'
LINK = 'echo "https://kaeso.example.com/setup#token=stp_1"; echo; echo "The link works once, for 24 hours."'
SETUP_ANSWERS = {
    "link": ({"kaeso-instance": LINK}, ["kaeso-instance"]),
    "set up": ({"kaeso-instance": 'echo "Kaeso is already set up: a user exists. Sign in instead."'}, ["kaeso-instance"]),
    "failed": ({"kaeso-instance": 'echo "Error: cannot connect to PostgreSQL" >&2; return 1'}, ["kaeso-instance"]),
    "older release": ({"kaeso-instance": NOT_FOUND, "kaeso": LINK}, ["kaeso-instance", "kaeso"]),
}


@pytest.mark.parametrize("answer", SETUP_ANSWERS, ids=list(SETUP_ANSWERS))
def test_the_setup_link_comes_from_the_running_gateway_under_either_name_and_a_failure_is_shown(answer, tmp_path):
    (tmp_path / ".env").write_text("KAESO_PUBLIC_URL=https://kaeso.example.com\n")
    bodies, tried = SETUP_ANSWERS[answer]
    cases = "".join(f'    {name}) {body} ;;\n' for name, body in bodies.items())
    fake = f'docker() {{ echo "$*" >>"{tmp_path}/calls"; case "$5" in\n{cases}  esac; }}'
    result = run_part(f'{fake}\nhere="{tmp_path}"; open_browser=no; print_setup_link', tmp_path)
    assert result.returncode == 0, result.stderr
    calls = [f"compose exec -T gateway {name} setup-link" for name in tried]
    assert (tmp_path / "calls").read_text().splitlines() == calls, "exec in the running gateway, never a one-off container whose output Docker logs"
    if answer in ("link", "older release"):
        assert "Open this link to create the first user:" in result.stdout
        assert "https://kaeso.example.com/setup#token=stp_1\n\nThe link works once" in result.stdout
    elif answer == "set up":
        assert "Kaeso is running at https://kaeso.example.com. Sign in there." in result.stdout
    else:
        assert "Error: cannot connect to PostgreSQL" in result.stderr
        assert f"couldn't print the setup link. Print it in {tmp_path} with: docker compose exec gateway kaeso-instance setup-link" in result.stdout
        assert "Sign in there" not in result.stdout


@pytest.mark.parametrize(
    ("env", "knows", "said"),
    [("KAESO_MAIL_TRANSPORT=log\n", True, True), ("KAESO_MAIL_TRANSPORT=log\n", False, True), ("KAESO_SMTP_HOST=smtp.example.com\n", True, False)],
    ids=["no email", "no email, and a release from before the command", "email"],
)
def test_an_install_that_sends_no_email_says_so_at_the_end(env, knows, said, tmp_path):
    (tmp_path / ".env").write_text(env)
    # An older kaeso-instance refuses the unknown command with 2, as clap does.
    fake = f'docker() {{ [ "$*" = "compose exec -T gateway kaeso-instance user invite-link --help" ] && return {0 if knows else 2}; exit 9; }}'
    result = run_part(f'{fake}\nhere="{tmp_path}"; say_no_email', tmp_path)
    assert result.returncode == 0, result.stderr
    assert ("sends no email yet" in result.stdout) is said, result.stdout
    assert (f"{tmp_path}/.env" in result.stdout) is said
    assert ("kaeso-instance user invite-link <email>" in result.stdout) is (said and knows), "it names no command this release lacks"


def test_the_setup_link_stays_closed_when_the_output_is_not_a_terminal(tmp_path):
    env = stub(tmp_path, "uname", "echo Darwin")
    stub(tmp_path, "open", f'touch "{tmp_path}/opened"')
    code, _, _ = run_detached("open_browser=yes; open_link 'https://localhost/setup#token=stp_1'", tmp_path, env)
    assert code == 0
    assert not (tmp_path / "opened").exists()


def test_no_open_is_an_option(tmp_path):
    with SCRIPT.open() as script:
        result = subprocess.run(["sh", "-s", "--", "--help"], stdin=script, capture_output=True, text=True)
    assert "--no-open" in result.stdout


def updater_stubs(tmp_path: Path, engine: str = "29.0.1", rootless: bool = False) -> dict[str, str]:
    options = "[name=seccomp,profile=builtin name=rootless name=cgroupns]" if rootless else "[name=seccomp,profile=builtin name=cgroupns]"
    return stub(
        tmp_path,
        "docker",
        f'''case "$*" in
  "version --format {{{{.Server.Version}}}}") echo {engine} ;;
  "info --format {{{{.SecurityOptions}}}}") echo "{options}" ;;
  "context inspect --format {{{{.Endpoints.docker.Host}}}}") echo unix:///run/user/1000/docker.sock ;;
  "compose --profile updater config --services") printf 'gateway\\nupdater\\n' ;;
  "compose --profile updater rm --stop --force updater") ;;
  "compose config --services") echo gateway; ! sed -n 's/ *#.*//; s/^COMPOSE_PROFILES=//p' .env | tr -d "\\"' " | tr , '\\n' | grep -qx updater || echo updater ;;
esac''',
    )


def env_after(call: str, tmp_path: Path, env_text: str, env: dict[str, str], fresh: bool = True) -> tuple[dict[str, str], subprocess.CompletedProcess]:
    (tmp_path / ".env").write_text(env_text)
    (tmp_path / ".env").chmod(0o600)
    result = run_part(f"updater=; fresh={'yes' if fresh else ''}; here=/srv/kaeso; {call}", tmp_path, env)
    assert result.returncode == 0, result.stderr
    lines = (tmp_path / ".env").read_text().splitlines()
    return dict(line.split("=", 1) for line in lines), result


def test_a_new_install_gets_the_updater_so_updates_install_by_themselves(tmp_path):
    settings, result = env_after("turn_on_updater", tmp_path, "KAESO_DOMAIN=localhost\n", updater_stubs(tmp_path))
    assert re.fullmatch(r"[0-9a-f]{96}", settings["KAESO_UPDATER_TOKEN"])
    assert settings["COMPOSE_PROFILES"] == "updater"
    assert settings["KAESO_DIR"] == "/srv/kaeso"
    assert "DOCKER_SOCKET" not in settings
    assert "Turning on the updater" not in result.stdout


def test_running_the_installer_again_turns_the_updater_on_and_says_so(tmp_path):
    settings, result = env_after("turn_on_updater", tmp_path, "KAESO_DOMAIN=localhost\n", updater_stubs(tmp_path), fresh=False)
    assert settings["COMPOSE_PROFILES"] == "updater"
    assert "Turning on the updater, so Kaeso can install new releases" in result.stdout


@pytest.mark.parametrize(
    ("profiles", "after"),
    [("edge", "edge,updater"), ("", "updater"), ("updater", "updater"), ("edge,updater", "edge,updater"), ("updaters", "updaters,updater")],
)
def test_the_updater_joins_the_profiles_already_on(profiles, after, tmp_path):
    settings, _ = env_after("turn_on_updater", tmp_path, f"KAESO_DOMAIN=localhost\nCOMPOSE_PROFILES={profiles}\n", updater_stubs(tmp_path))
    assert settings["COMPOSE_PROFILES"] == after
    assert stat.S_IMODE((tmp_path / ".env").stat().st_mode) == 0o600


def test_rootless_docker_gets_its_own_socket(tmp_path):
    settings, _ = env_after("turn_on_updater", tmp_path, "KAESO_DOMAIN=localhost\n", updater_stubs(tmp_path, rootless=True))
    assert settings["DOCKER_SOCKET"] == "/run/user/1000/docker.sock"


@pytest.mark.parametrize(
    ("env_text", "call", "engine"),
    [
        ("KAESO_DOMAIN=localhost\nKAESO_UPDATER_TOKEN=kept\n", "turn_on_updater", "29.0.1"),
        ("KAESO_DOMAIN=localhost\n", "turn_on_updater", "24.0.7"),
    ],
)
def test_the_updater_is_left_as_it_is(env_text, call, engine, tmp_path):
    settings, result = env_after(call, tmp_path, env_text, updater_stubs(tmp_path, engine=engine))
    assert set(settings) <= {"KAESO_DOMAIN", "KAESO_UPDATER_TOKEN"}
    assert settings.get("KAESO_UPDATER_TOKEN") in (None, "kept")
    if engine.startswith("24"):
        assert "The updater needs Docker Engine 25 or newer, and this is 24.0.7" in result.stderr


OFF = "KAESO_DOMAIN=localhost\nKAESO_NO_UPDATER=yes\n"


def test_a_new_install_remembers_that_its_updater_stays_off(tmp_path):
    (tmp_path / ".env").write_text("KAESO_DOMAIN=localhost\n")
    for given in ("updater=no; ", "updater=; ", "updater=; "):
        result = run_part(f"{given}here=/srv/kaeso; fresh=; choose_updater", tmp_path, updater_stubs(tmp_path))
        assert result.returncode == 0, result.stderr
        assert (tmp_path / ".env").read_text() == OFF, given
        assert "The updater is off, so Kaeso updates only by hand. To turn it on, run the installer with --updater." in result.stdout


@pytest.mark.parametrize("call", ["updater=yes", "updater="], ids=["asked", "never-chosen"])
def test_the_updater_goes_on_when_asked_or_never_chosen(call, tmp_path):
    (tmp_path / ".env").write_text(OFF if call == "updater=yes" else "KAESO_DOMAIN=localhost\n")
    result = run_part(f"{call}; here=/srv/kaeso; fresh=; choose_updater", tmp_path, updater_stubs(tmp_path))
    assert result.returncode == 0, result.stderr
    settings = dict(line.split("=", 1) for line in (tmp_path / ".env").read_text().splitlines())
    assert "KAESO_NO_UPDATER" not in settings
    assert settings["COMPOSE_PROFILES"] == "updater"
    assert "Turning on the updater, so Kaeso can install new releases. To keep it off, run the installer with --no-updater." in result.stdout


@pytest.mark.parametrize(("setting", "on"), [("yes", False), ("no", True)])
def test_the_updater_s_choice_is_an_option_and_a_variable(setting, on, with_updater, tmp_path):
    (with_updater.work / "compose.override.yaml").unlink()
    with_updater.env["KAESO_NO_UPDATER"] = setting
    stub(tmp_path, "curl", "exit 7")
    more = """"version --format {{.Server.Version}}") echo 29.0.1 ;;"""
    path = tmp_path / "bin" / "docker"
    path.write_text(path.read_text().replace('case "$*" in', f'case "$*" in\n  {more}', 1))
    ran = with_updater.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    env = (with_updater.work / ".env").read_text()
    assert ("KAESO_UPDATER_TOKEN=" in env) is on
    assert ("KAESO_NO_UPDATER=yes" in env) is not on


def test_an_updater_an_earlier_installer_or_a_person_turned_on_stays_on(tmp_path):
    env = OFF + "KAESO_UPDATER_TOKEN=kept\nCOMPOSE_PROFILES=updater\nKAESO_DIR=/srv/kaeso\n"
    (tmp_path / ".env").write_text(env)
    result = run_part("updater=; here=/srv/kaeso; fresh=; choose_updater", tmp_path, updater_stubs(tmp_path))
    assert (result.returncode, result.stdout) == (0, ""), "released installers know no such choice"
    assert (tmp_path / ".env").read_text() == env


def test_no_updater_turns_a_running_updater_off(with_updater):
    env = with_updater.work / ".env"
    kept = env.read_text().replace("COMPOSE_PROFILES=updater\n", "")
    env.write_text(f"{kept}KAESO_UPDATER_TOKEN=secret\nKAESO_DIR=/srv/kaeso\nCOMPOSE_PROFILES=metrics,updater\n")
    ran = with_updater.run("--no-updater")
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert env.read_text() == f"{kept}COMPOSE_PROFILES=metrics\nKAESO_NO_UPDATER=yes\n"
    assert "The updater's token is in a file that compose.override.yaml names; take it out there, too" in ran.stderr
    assert UPDATER_OFF in with_updater.calls()
    assert not (with_updater.state / "updater").exists(), "and nothing starts it again"
    assert "Kaeso updates only by hand" in ran.stdout


def test_no_updater_works_on_a_release_without_docker_filter(with_updater):
    (with_updater.state / "older").touch()
    ran = with_updater.run("--no-updater")
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "compose --profile updater rm --stop --force updater docker-proxy" in with_updater.calls()


def test_no_updater_never_removes_everything_when_compose_names_nothing(with_updater):
    (with_updater.state / "unreadable").touch()
    env = (with_updater.work / ".env").read_text()
    ran = with_updater.run("--no-updater")
    assert ran.returncode == 1
    assert "The updater couldn't be removed, so it stays on." in ran.stderr
    assert not any(" rm " in call for call in with_updater.calls())
    assert (with_updater.work / ".env").read_text() == env
    assert with_updater.updater() == "running"


def test_no_updater_removes_one_that_env_turned_off_but_that_still_runs(with_updater):
    (with_updater.state / "no-profile").touch()
    env = with_updater.work / ".env"
    env.write_text(env.read_text().replace("COMPOSE_PROFILES=updater\n", ""))
    ran = with_updater.run("--no-updater")
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert not (with_updater.state / "updater").exists()


@pytest.mark.parametrize("profiles", ['"updater"', "'metrics,updater'", "metrics, updater", "updater # mine"])
def test_every_way_to_write_the_profiles_is_read_as_compose_reads_it(profiles, tmp_path):
    others = "metrics" if "metrics" in profiles else None
    (tmp_path / ".env").write_text(f"KAESO_DOMAIN=localhost\nKAESO_UPDATER_TOKEN=kept\nCOMPOSE_PROFILES={profiles}\n")
    env = updater_stubs(tmp_path)
    on = run_part("updater=yes; here=/srv/kaeso; fresh=; choose_updater", tmp_path, env)
    assert (on.returncode, on.stdout) == (0, ""), "it is on already"
    off = run_part("updater=no; here=/srv/kaeso; fresh=; choose_updater", tmp_path, env)
    assert off.returncode == 0, off.stderr
    assert (tmp_path / ".env").read_text() == "KAESO_DOMAIN=localhost\n" + (f"COMPOSE_PROFILES={others}\n" if others else "") + "KAESO_NO_UPDATER=yes\n"
    again = run_part("updater=yes; here=/srv/kaeso; fresh=; choose_updater", tmp_path, env)
    assert again.returncode == 0, again.stderr
    assert f"COMPOSE_PROFILES={others + ',' if others else ''}updater\n" in (tmp_path / ".env").read_text()


@pytest.mark.parametrize("call", ["updater=no; choose_updater", "public_url=https://ai.example.com; public_address", "find_project; keep_project"])
def test_a_line_added_to_env_never_runs_into_the_last_one(call, tmp_path):
    (tmp_path / ".env").write_text("KAESO_DOMAIN=localhost\nKAESO_SMTP_PASSWORD=secret")
    result = run_part(f"here=/srv/kaeso; fresh=yes; {call}", tmp_path, {**updater_stubs(tmp_path), "COMPOSE_PROJECT_NAME": "team"})
    assert result.returncode == 0, result.stderr
    lines = (tmp_path / ".env").read_text().splitlines()
    assert lines[:2] == ["KAESO_DOMAIN=localhost", "KAESO_SMTP_PASSWORD=secret"] and len(lines) == 3


def test_an_empty_address_is_replaced_once(tmp_path):
    (tmp_path / ".env").write_text("KAESO_DOMAIN=:80\nKAESO_PUBLIC_URL=\nKAESO_SMTP_FROM=kaeso@example.com\n")
    for _ in range(2):
        assert run_part("public_url=; public_address", tmp_path).returncode == 0
        assert (tmp_path / ".env").read_text() == "KAESO_DOMAIN=:80\nKAESO_SMTP_FROM=kaeso@example.com\nKAESO_PUBLIC_URL=http://localhost\n"


def test_a_run_that_leaves_an_address_or_a_release_as_it_is_says_so(with_updater):
    ran = with_updater.run("--public-url", "https://ai.example.com", "--version", "40.7.0")
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "This install keeps its address http://localhost. To change it, set KAESO_PUBLIC_URL in .env" in ran.stderr
    assert "This install stays on 40.6.0. To update it, add --update to --version 40.7.0." in ran.stderr
    ran = with_updater.run("--public-url", "http://localhost", "--version", "v40.6.0")
    assert "This install" not in ran.stderr
    own = with_updater.work / "compose.yaml"
    own.write_text(own.read_text().replace("ghcr.io/logicplanes/", "registry.example.com/"))
    assert "This install stays on" not in with_updater.run("--version", "40.7.0").stderr, "its release isn't known"


def test_a_second_run_finds_the_compose_project_the_first_one_used(tmp_path):
    (tmp_path / ".env").write_text("KAESO_DOMAIN=localhost\n")
    env = {"COMPOSE_PROJECT_NAME": "team"}
    assert run_part("fresh=yes; find_project; keep_project; echo $project", tmp_path, env).stdout == "team\n"
    assert run_part("unset COMPOSE_PROJECT_NAME; find_project; echo $project", tmp_path).stdout == "team\n"
    for quoted in ('"team"', "'team'"):
        (tmp_path / ".env").write_text(f"COMPOSE_PROJECT_NAME={quoted}\n")
        assert run_part("unset COMPOSE_PROJECT_NAME; find_project; echo $project", tmp_path).stdout == "team\n"


@pytest.mark.parametrize("containers", ["c1", ""])
def test_an_install_made_under_a_name_that_was_not_kept_keeps_it_now(containers, tmp_path):
    (tmp_path / ".env").write_text("KAESO_DOMAIN=localhost\n")
    env = {"COMPOSE_PROJECT_NAME": "team", **stub(tmp_path, "docker", f'[ "$*" != "ps -aq --filter label=com.docker.compose.project=team" ] || echo "{containers}"')}
    assert run_part("fresh=; find_project; keep_project", tmp_path, env).returncode == 0
    assert ("COMPOSE_PROJECT_NAME=team" in (tmp_path / ".env").read_text()) is bool(containers), "a name of something else is not kept"


def test_the_installer_run_in_an_install_uses_that_folder(tmp_path):
    (tmp_path / "compose.yaml").write_text("services: {}\n")
    (tmp_path / ".env").write_text("KAESO_DOMAIN=localhost\n")
    assert run_part("is_install .", tmp_path).returncode == 0
    (tmp_path / ".env").write_text("OTHER=1\n")
    assert run_part("is_install .", tmp_path).returncode == 1


@pytest.mark.parametrize(
    ("a", "b", "is_newer"),
    [
        ("40.6.0", "40.6.0-rc.8", True),
        ("40.6.0-rc.8", "40.6.0", False),
        ("40.6.0-rc.10", "40.6.0-rc.9", True),
        ("40.6.1", "40.6.0", True),
        ("41.0.0", "40.99.99", True),
        ("40.6.0", "40.6.0", False),
        ("40.5.6", "40.6.0-rc.1", False),
        ("40.6.0-rc.1", "40.6.0-beta.2", True),
    ],
)
def test_versions_compare_as_semantic_versioning_says(a, b, is_newer, tmp_path):
    assert (run_part(f"newer {a} {b}", tmp_path).returncode == 0) is is_newer


def release_dir(tmp_path: Path, version: str, compose: str, digest: str | None = None, latest: bool = False) -> None:
    import hashlib

    for folder in [tmp_path / "releases" / "download" / f"v{version}"] + ([tmp_path / "releases" / "latest" / "download"] if latest else []):
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "compose.yaml").write_text(compose)
        sha = digest or hashlib.sha256(compose.encode()).hexdigest()
        (folder / "release.json").write_text(json.dumps({"schema": 1, "version": version, "compose": {"name": "compose.yaml", "sha256": sha}}, indent=2))


def compose_of(version: str) -> str:
    return f"services:\n  gateway:\n    image: ghcr.io/logicplanes/kaeso-gateway:{version}@sha256:{'a' * 64}\n"


# For the parts that run without an install: no release ran here after the one asked for.
NOT_BEYOND = "going_on=; beyond() { later=; }; "


def update_in(tmp_path: Path, version: str = "latest") -> subprocess.CompletedProcess:
    install = tmp_path / "kaeso"
    return run_part(
        f'{NOT_BEYOND}cd "{install}"; version={version}; here="{install}"; updated=; update_compose; echo "updated=$updated"',
        tmp_path,
        {"KAESO_RELEASES_URL": (tmp_path / "releases").as_uri()},
    )


def an_install(tmp_path: Path, version: str) -> Path:
    install = tmp_path / "kaeso"
    install.mkdir()
    (install / "compose.yaml").write_text(compose_of(version))
    (install / "compose.yaml").chmod(0o660)
    return install


def test_update_installs_the_newest_stable_release_after_checking_its_hash(tmp_path):
    install = an_install(tmp_path, "40.6.0-rc.8")
    inode = (install / "compose.yaml").stat().st_ino
    release_dir(tmp_path, "40.6.0", compose_of("40.6.0"), latest=True)
    result = update_in(tmp_path)
    assert result.returncode == 0, result.stderr
    assert "Updating Kaeso in" in result.stdout and "from 40.6.0-rc.8 to 40.6.0" in result.stdout
    assert "updated=40.6.0-rc.8" in result.stdout
    assert (install / "compose.yaml").read_text() == compose_of("40.6.0")
    assert (install / "compose.yaml.previous").read_text() == compose_of("40.6.0-rc.8")
    assert (install / "compose.yaml").stat().st_ino == inode, "written in place, so the updater's mount still sees it"
    assert stat.S_IMODE((install / "compose.yaml").stat().st_mode) == 0o660
    assert sorted(p.name for p in install.iterdir()) == ["compose.yaml", "compose.yaml.previous"]


def test_update_installs_the_release_version_names(tmp_path):
    install = an_install(tmp_path, "40.6.0-rc.8")
    release_dir(tmp_path, "40.6.0-rc.9", compose_of("40.6.0-rc.9"))
    result = update_in(tmp_path, "40.6.0-rc.9")
    assert result.returncode == 0, result.stderr
    assert (install / "compose.yaml").read_text() == compose_of("40.6.0-rc.9")


def test_update_refuses_a_compose_file_that_does_not_match_the_manifest(tmp_path):
    install = an_install(tmp_path, "40.6.0-rc.8")
    release_dir(tmp_path, "40.6.0", compose_of("40.6.0"), digest="b" * 64, latest=True)
    result = update_in(tmp_path)
    assert result.returncode == 1
    assert "doesn't match its release's manifest, so the install stays as it is" in result.stderr
    assert (install / "compose.yaml").read_text() == compose_of("40.6.0-rc.8")
    assert sorted(p.name for p in install.iterdir()) == ["compose.yaml"]


def test_update_never_goes_back_to_an_older_release(tmp_path):
    install = an_install(tmp_path, "40.6.0-rc.8")
    release_dir(tmp_path, "40.5.6", compose_of("40.5.6"), latest=True)
    result = update_in(tmp_path)
    assert result.returncode == 1
    assert "Kaeso 40.6.0-rc.8 runs here, which is newer than 40.5.6" in result.stderr
    assert (install / "compose.yaml").read_text() == compose_of("40.6.0-rc.8")


def test_update_to_the_running_release_just_starts_it(tmp_path):
    install = an_install(tmp_path, "40.6.0")
    release_dir(tmp_path, "40.6.0", compose_of("40.6.0"), latest=True)
    result = update_in(tmp_path)
    assert result.returncode == 0, result.stderr
    assert "Kaeso 40.6.0 is installed in" in result.stdout
    assert "updated=\n" in result.stdout
    assert sorted(p.name for p in install.iterdir()) == ["compose.yaml"]


def test_update_that_cannot_download_changes_nothing(tmp_path):
    install = an_install(tmp_path, "40.6.0-rc.8")
    (tmp_path / "releases").mkdir()
    result = update_in(tmp_path, "9.9.9")
    assert result.returncode == 1
    assert "Couldn't download" in result.stderr
    assert sorted(p.name for p in install.iterdir()) == ["compose.yaml"]


def check_settings_in(tmp_path: Path, answer: str, code: int) -> subprocess.CompletedProcess:
    (tmp_path / "answer").write_text(answer + "\n")
    fake = f'docker() {{ echo "docker $*" >>"{tmp_path}/calls"; cat "{tmp_path}/answer"; return {code}; }}'
    return run_part(f'{fake}; cd "{tmp_path / "kaeso"}"; fresh=; target=40.7.0; updated=40.6.0; check_settings; echo checked', tmp_path)


def test_an_update_whose_gateway_refuses_the_settings_keeps_the_running_release(tmp_path):
    install = an_install(tmp_path, "40.7.0")
    (install / "compose.yaml.previous").write_text(compose_of("40.6.0"))
    refusal = "Error: configuration: KAESO_KPMR_INTERVAL (kpmr.interval) is 1m, and it must be `auto` or at least 5m"
    result = check_settings_in(tmp_path, refusal, 1)
    assert result.returncode == 1
    assert refusal in result.stderr
    assert "Kaeso 40.7.0 refused this install's settings, so this install keeps running 40.6.0" in result.stderr
    assert (install / "compose.yaml").read_text() == compose_of("40.6.0")
    assert (tmp_path / "calls").read_text() == "docker compose run --rm --no-deps -T gateway config check\n"


def refused_update_in(tmp_path: Path) -> subprocess.CompletedProcess:
    (tmp_path / "answer").write_text("Error: configuration: KAESO_KPMR_INTERVAL (kpmr.interval) is 1m\n")
    fake = f'docker() {{ cat "{tmp_path}/answer"; return 1; }}'
    install = tmp_path / "kaeso"
    return run_part(
        f'{fake}; {NOT_BEYOND}cd "{install}"; version=40.7.0; here="{install}"; fresh=; updated=; update_compose; check_settings',
        tmp_path,
        {"KAESO_RELEASES_URL": (tmp_path / "releases").as_uri()},
    )


def test_a_refused_update_leaves_no_compose_backup_behind(tmp_path):
    install = an_install(tmp_path, "40.6.0")
    release_dir(tmp_path, "40.7.0", compose_of("40.7.0"))
    result = refused_update_in(tmp_path)
    assert result.returncode == 1
    assert "keeps running 40.6.0" in result.stderr
    assert (install / "compose.yaml").read_text() == compose_of("40.6.0")
    assert sorted(p.name for p in install.iterdir()) == ["compose.yaml"]


def test_a_refused_update_keeps_the_compose_file_an_earlier_update_left(tmp_path):
    install = an_install(tmp_path, "40.6.0")
    earlier = (compose_of("40.5.0") + "\n\n").encode()
    (install / "compose.yaml.previous").write_bytes(earlier)
    (install / "compose.yaml.previous").chmod(0o640)
    inode = (install / "compose.yaml.previous").stat().st_ino
    release_dir(tmp_path, "40.7.0", compose_of("40.7.0"))
    result = refused_update_in(tmp_path)
    assert result.returncode == 1
    assert (install / "compose.yaml").read_text() == compose_of("40.6.0")
    assert (install / "compose.yaml.previous").read_bytes() == earlier
    assert (install / "compose.yaml.previous").stat().st_ino == inode
    assert stat.S_IMODE((install / "compose.yaml.previous").stat().st_mode) == 0o640
    assert sorted(p.name for p in install.iterdir()) == ["compose.yaml", "compose.yaml.previous"]


@pytest.mark.parametrize(
    ("answer", "code"),
    [("The configuration is valid.", 0), ("error: unrecognized subcommand 'config'", 2)],
)
def test_an_update_whose_gateway_takes_the_settings_or_cannot_check_them_goes_on(answer, code, tmp_path):
    install = an_install(tmp_path, "40.7.0")
    result = check_settings_in(tmp_path, answer, code)
    assert result.returncode == 0, result.stderr
    assert "checked" in result.stdout
    assert (install / "compose.yaml").read_text() == compose_of("40.7.0")


def test_a_fresh_install_checks_no_settings(tmp_path):
    (tmp_path / "kaeso").mkdir()
    result = run_part(f'docker() {{ echo called >"{tmp_path}/calls"; }}; fresh=yes; updated=; check_settings; echo checked', tmp_path)
    assert result.returncode == 0, result.stderr
    assert not (tmp_path / "calls").exists()


def test_starting_an_install_again_checks_its_settings_and_refuses_without_touching_its_files(tmp_path):
    install = an_install(tmp_path, "40.7.0")
    (install / "compose.yaml.previous").write_text(compose_of("40.6.0"))
    refusal = "Error: configuration: KAESO_SMTP_USER (smtp.user) is set without KAESO_SMTP_PASSWORD (smtp.password)"
    (tmp_path / "answer").write_text(refusal + "\n")
    fake = f'docker() {{ echo "docker $*" >>"{tmp_path}/calls"; cat "{tmp_path}/answer"; return 1; }}'
    result = run_part(f'{fake}; cd "{install}"; fresh=; updated=; check_settings; echo checked', tmp_path)
    assert result.returncode == 1
    assert refusal in result.stderr
    assert "Kaeso refused this install's settings, so the installer doesn't start it." in result.stderr
    assert "checked" not in result.stdout
    assert (install / "compose.yaml").read_text() == compose_of("40.7.0")
    assert (install / "compose.yaml.previous").read_text() == compose_of("40.6.0")


def gateway_running(*containers: tuple[str, str], ps: str = "") -> str:
    """A docker function whose install has these gateway containers, by name and image, listed in this order."""
    listed = "".join(f"echo '{name} id{i}'; " for i, (name, _) in enumerate(containers)) or ":"
    inspected = "".join(f'"inspect --format {{{{.Config.Image}}}} id{i}") echo "{image}" ;; ' for i, (_, image) in enumerate(containers))
    return f'''docker() {{
  case "$*" in
    "compose ps -a --format {{{{.Name}}}} {{{{.ID}}}} gateway") {ps or listed} ;;
    {inspected}
    *) return 1 ;;
  esac
}}'''


def gateway_image(version: str) -> str:
    return f"ghcr.io/logicplanes/kaeso-gateway:{version}@sha256:{'a' * 64}"


def on(version: str) -> tuple[str, str]:
    return ("kaeso-gateway-1", gateway_image(version))


@pytest.mark.parametrize(
    ("previous", "docker", "unfinished"),
    [
        ("40.6.0", gateway_running(on("40.6.0")), True),
        ("40.6.0", gateway_running(on("40.7.0")), False),
        (None, gateway_running(on("40.6.0")), False),
        ("40.5.0", gateway_running(on("40.6.0")), False),
        ("40.6.0", gateway_running(), False),
        ("40.6.0", gateway_running(("kaeso-gateway-1", "kaeso-gateway:local")), False),
        ("40.8.0", gateway_running(on("40.8.0")), False),
        ("40.6.0", gateway_running(("kaeso-gateway-1-previous", gateway_image("40.6.0")), on("40.7.0")), False),
        ("40.6.0", gateway_running(("499506a0bbcd_kaeso-gateway-1", gateway_image("40.7.0")), on("40.6.0")), True),
        ("40.6.0", gateway_running(ps="exit 1"), False),
    ],
    ids=["halfway", "switched", "no-backup", "other-backup", "no-container", "local-image", "downgrade", "updater-kept-old", "compose-made-new", "ps-fails"],
)
def test_an_update_that_stopped_before_its_release_started_counts_as_unfinished(previous, docker, unfinished, tmp_path):
    install = an_install(tmp_path, "40.7.0")
    if previous:
        (install / "compose.yaml.previous").write_text(compose_of(previous))
    result = run_part(
        f'{docker}; cd "{install}"; here="{install}"; updated=; '
        'if unfinished_update; then echo "updated=$updated target=$target"; else echo finished; fi',
        tmp_path,
    )
    assert result.returncode == 0, result.stderr
    if unfinished:
        assert "Updating Kaeso in" in result.stdout and "from 40.6.0 to 40.7.0" in result.stdout
        assert "updated=40.6.0 target=40.7.0" in result.stdout
    else:
        assert result.stdout.strip() == "finished"


def halfway_update_to(tmp_path: Path, version: str, refuses: bool) -> subprocess.CompletedProcess:
    """An --update to that release, in an install whose last update wrote 40.7.0's compose.yaml and stopped
    with the gateway still on 40.6.0."""
    install = an_install(tmp_path, "40.7.0")
    (install / "compose.yaml.previous").write_text(compose_of("40.6.0"))
    release_dir(tmp_path, version, compose_of(version), latest=True)
    check = "echo 'Error: configuration: KAESO_KPMR_INTERVAL (kpmr.interval) is 1m'; return 1" if refuses else "return 0"
    docker = gateway_running(on("40.6.0")).replace("*) return 1 ;;", f'"compose run --rm --no-deps -T gateway config check") {check} ;;\n    *) return 1 ;;')
    return run_part(
        f'{docker}; {NOT_BEYOND}cd "{install}"; version=latest; here="{install}"; fresh=; updated=; update_compose; check_settings; echo "updated=$updated"',
        tmp_path,
        {"KAESO_RELEASES_URL": (tmp_path / "releases").as_uri()},
    )


def test_an_update_to_a_newer_release_after_one_that_stopped_halfway_updates_from_the_release_that_runs(tmp_path):
    result = halfway_update_to(tmp_path, "40.8.0", refuses=False)
    assert result.returncode == 0, result.stderr
    assert "from 40.6.0 to 40.8.0" in result.stdout
    assert "updated=40.6.0" in result.stdout
    assert (tmp_path / "kaeso" / "compose.yaml").read_text() == compose_of("40.8.0")
    assert (tmp_path / "kaeso" / "compose.yaml.previous").read_text() == compose_of("40.6.0"), "the release that ran, not 40.7.0"


def test_a_refused_update_after_one_that_stopped_halfway_keeps_the_release_that_runs(tmp_path):
    result = halfway_update_to(tmp_path, "40.8.0", refuses=True)
    assert result.returncode == 1
    assert "Kaeso 40.8.0 refused this install's settings, so this install keeps running 40.6.0" in result.stderr
    assert (tmp_path / "kaeso" / "compose.yaml").read_text() == compose_of("40.6.0")
    assert sorted(p.name for p in (tmp_path / "kaeso").iterdir()) == ["compose.yaml"]


def test_an_update_to_the_release_that_runs_after_one_that_stopped_halfway_goes_back_to_its_compose_file(tmp_path):
    result = halfway_update_to(tmp_path, "40.6.0", refuses=False)
    assert result.returncode == 0, result.stderr
    assert "Kaeso 40.6.0 is installed in" in result.stdout
    assert "updated=\n" in result.stdout
    assert (tmp_path / "kaeso" / "compose.yaml").read_text() == compose_of("40.6.0")
    assert sorted(p.name for p in (tmp_path / "kaeso").iterdir()) == ["compose.yaml"]


@pytest.mark.parametrize(
    ("answer", "code"),
    [
        ("The configuration is valid.", 0),
        ("error: unrecognized subcommand 'config'", 2),
        ("Error response from daemon: Pool overlaps with other one on this address space", 1),
    ],
    ids=["valid", "no-check", "compose-error"],
)
def test_starting_an_install_again_goes_on_unless_the_gateway_refuses_its_settings(answer, code, tmp_path):
    an_install(tmp_path, "40.7.0")
    (tmp_path / "answer").write_text(answer + "\n")
    fake = f'docker() {{ cat "{tmp_path}/answer"; return {code}; }}'
    result = run_part(f'{fake}; cd "{tmp_path / "kaeso"}"; fresh=; updated=; check_settings; echo checked', tmp_path)
    assert result.returncode == 0, result.stderr
    assert "checked" in result.stdout


def compose_with_console(version: str) -> str:
    return compose_of(version) + f"  console:\n    image: ghcr.io/logicplanes/kaeso-console:{version}@sha256:{'b' * 64}\n"


UPDATER_OFF = "compose --profile updater rm --stop --force updater updater-init docker-proxy docker-filter"


def docker_for_updates(tmp_path: Path, state: Path, more: str = "") -> dict[str, str]:
    """A Docker engine with one Kaeso install: its gateway container, the images it has, a registry that
    can be offline, and a 40.7.0 gateway that refuses KAESO_KPMR_INTERVAL=1m."""
    return stub(
        tmp_path,
        "docker",
        f'''S="{state}"
echo "$*" >>"$S/calls"
case "$*" in
  {more}
  info | "info --format {{{{.SecurityOptions}}}}") ;;
  "info --format {{{{.Architecture}}}}") echo x86_64 ;;
  "info --format {{{{.MemTotal}}}}") echo 8000000000 ;;
  "compose version --short") echo 2.40.0 ;;
  "ps -a --filter"*) ;;
  "compose ps -a --format {{{{.Name}}}} {{{{.ID}}}} gateway") [ ! -s "$S/started" ] || echo "kaeso-gateway-1 c0ffee" ;;
  "inspect --format {{{{.Config.Image}}}} c0ffee") cat "$S/started" ;;
  "compose ps -q --status running caddy") [ -f "$S/own-proxy" ] || echo caddy ;;
  "compose exec -T caddy wget "*" http://gateway:8080/platform/v1/auth/methods") [ ! -f "$S/gateway-down" ] ;;
  "compose port caddy "*) cat "$S/port" 2>/dev/null || : ;;
  "compose config --images") sed -n 's/^ *image: //p' compose.yaml ;;
  "image inspect "*) grep -qxF "$3" "$S/pulled" ;;
  "info --format {{{{.DockerRootDir}}}}") echo "$S" ;;
  "compose pull"*)
    [ ! -f "$S/cut-off" ] || {{ rm "$S/cut-off"; echo "unexpected EOF" >&2; exit 1; }}
    [ ! -s "$S/offline" ] || {{ cat "$S/offline" >&2; exit 1; }}
    [ ! -f "$S/offline" ] || {{ echo "Error response from daemon: Get https://ghcr.io/v2/: net/http: TLS handshake timeout" >&2; exit 1; }}
    sed -n 's/^ *image: //p' compose.yaml >>"$S/pulled" ;;
  "run --rm --user 0:0 -v "*) ;;
  "compose run --rm --no-deps -T gateway config check")
    if grep -q 'kaeso-gateway:40.7.0' compose.yaml && grep -q '^KAESO_KPMR_INTERVAL=1m$' .env; then
      echo 'Error: configuration: KAESO_KPMR_INTERVAL (kpmr.interval) is 1m, and it must be auto or at least 5m' >&2
      exit 1
    fi
    echo "The configuration is valid." ;;
  "compose up "*) sed -n 's/^ *image: \\(.*kaeso-gateway.*\\)/\\1/p' compose.yaml >"$S/started" ;;
  "compose exec -T gateway kaeso-instance setup-link") exit 1 ;;
  "compose exec -T gateway kaeso-instance --version") echo "kaeso-instance 40.7.0" ;;
  *) echo "unexpected: docker $*" >&2; exit 99 ;;
esac''',
    )


DISK_FULL = "failed to register layer: write /usr/bin/clickhouse: no space left on device"


@pytest.mark.parametrize(
    ("answer", "said"),
    [
        (DISK_FULL, "Docker's disk is full ("),
        ("toomanyrequests: You have reached your pull rate limit.", "The registry takes no more downloads from this address for now"),
        ("dial tcp: lookup ghcr.io: no such host", "Check that this machine reaches ghcr.io and Docker Hub on port 443"),
    ],
    ids=["disk", "limit", "network"],
)
def test_images_that_cannot_be_downloaded_are_told_apart(answer, said, tmp_path):
    state = tmp_path / "state"
    state.mkdir()
    (state / "offline").write_text(f"{answer}\n")
    result = run_part("download_again", tmp_path, docker_for_updates(tmp_path, state))
    assert result.returncode == 1
    assert said in result.stderr and "run the installer again" in result.stderr
    assert answer in result.stderr, "what Docker said is there too"
    assert ("connection" in result.stderr or "reaches" in result.stderr) == (answer not in (DISK_FULL, "toomanyrequests: You have reached your pull rate limit."))


@pytest.mark.parametrize(("free", "full"), [("20", True), ("99", True), ("100", False), ("50000", False), ("", False)])
def test_a_start_that_failed_names_a_full_disk(free, full, tmp_path):
    state = tmp_path / "state"
    state.mkdir()
    env = {**docker_for_updates(tmp_path, state, '"compose ps -a --format {{.Service}}|{{.State}}|{{.Health}}|{{.ExitCode}}" | "compose logs "*) ;;')}
    stub(tmp_path, "df", f'printf "Filesystem 1048576-blocks Used Available Capacity Mounted on\\n/dev/a 5000 4900 {free} 99%% /\\n"')
    (tmp_path / "log").write_text("dependency failed to start: container kaeso-postgres-1 is unhealthy\n")
    result = run_part('here=/srv/kaeso; updated=; explain_failure log', tmp_path, env)
    assert result.returncode == 1
    assert "kaeso-postgres-1 is unhealthy" in result.stderr
    assert (f"Docker's disk is full ({free} MB free)" in result.stderr) == full, result.stderr
    assert ("Fix the cause above" in result.stderr) != full


def test_a_download_that_was_cut_off_goes_on(tmp_path):
    state = tmp_path / "state"
    state.mkdir()
    (state / "cut-off").touch()
    env = docker_for_updates(tmp_path, state)
    (tmp_path / "compose.yaml").write_text(compose_with_console("40.7.0"))
    result = run_part(f'cd "{tmp_path}"; docker compose pull --quiet </dev/null || download_again; echo went on', tmp_path, env)
    assert result.returncode == 0, result.stderr
    assert "went on" in result.stdout


@pytest.mark.parametrize("again", [["--update"], []], ids=["update", "plain"])
def test_an_update_whose_pull_failed_checks_the_settings_when_run_again(again, tmp_path):
    install = an_install(tmp_path, "40.6.0")
    (install / "compose.yaml").write_text(compose_with_console("40.6.0"))
    (install / ".env").write_text(
        "KAESO_DOMAIN=:80\nKAESO_PUBLIC_URL=http://localhost\nEDGE_SUBNET=172.31.83.0/24\n"
        "KAESO_UPDATER_TOKEN=kept\nCOMPOSE_PROFILES=updater\nKAESO_KPMR_INTERVAL=1m\n"
    )
    (install / "master-keys").write_text("kept\n")
    release_dir(tmp_path, "40.7.0", compose_with_console("40.7.0"), latest=True)
    state = tmp_path / "state"
    state.mkdir()
    (state / "pulled").write_text("".join(f"{line.split('image: ')[1]}\n" for line in compose_with_console("40.6.0").splitlines() if "image: " in line))
    (state / "started").write_text(gateway_image("40.6.0") + "\n")
    env = {**docker_for_updates(tmp_path, state), "KAESO_RELEASES_URL": (tmp_path / "releases").as_uri(), "COMPOSE_PROJECT_NAME": "kaeso"}

    def install_with(*args: str) -> subprocess.CompletedProcess:
        with SCRIPT.open() as script:
            return subprocess.run(
                ["sh", "-s", "--", "--dir", str(install), "--no-open", *args],
                stdin=script, env={**os.environ, **env}, capture_output=True, text=True, timeout=60, start_new_session=True,
            )

    (state / "offline").touch()
    first = install_with("--update")
    assert first.returncode == 1, first.stdout + first.stderr
    assert "Couldn't download Kaeso's images" in first.stderr
    assert (install / "compose.yaml").read_text() == compose_with_console("40.7.0")

    (state / "offline").unlink()
    refused = install_with(*again)
    assert refused.returncode == 1, refused.stdout + refused.stderr
    assert "from 40.6.0 to 40.7.0" in refused.stdout
    assert "KAESO_KPMR_INTERVAL (kpmr.interval) is 1m" in refused.stderr
    assert "Kaeso 40.7.0 refused this install's settings, so this install keeps running 40.6.0" in refused.stderr
    assert (install / "compose.yaml").read_text() == compose_with_console("40.6.0")
    assert not (install / "compose.yaml.previous").exists(), "it was a copy of the compose.yaml that runs"
    assert (state / "started").read_text().strip() == gateway_image("40.6.0")
    assert not any(line.startswith("compose up") for line in (state / "calls").read_text().splitlines())

    (install / ".env").write_text((install / ".env").read_text().replace("KAESO_KPMR_INTERVAL=1m\n", "KAESO_KPMR_INTERVAL=5m\n"))
    fixed = install_with("--update")
    assert fixed.returncode == 0, fixed.stdout + fixed.stderr
    assert "from 40.6.0 to 40.7.0" in fixed.stdout
    assert "Kaeso is running at http://localhost" in fixed.stdout
    assert (install / "compose.yaml").read_text() == compose_with_console("40.7.0")
    assert (install / "compose.yaml.previous").read_text() == compose_with_console("40.6.0")
    assert (state / "started").read_text().strip() == gateway_image("40.7.0")


# The updater of docker_for_updates: a container that runs or not, its record, and what a test has happen when the
# installer reads the record, stops the updater or starts it.
UPDATER = """"ps -a --filter label=com.docker.compose.project=kaeso --filter label=com.docker.compose.service=updater --format {{.ID}} {{.State}} {{.Status}}")
    [ ! -f "$S/updater" ] || echo "updater1 $(cat "$S/updater") Up 2 minutes ($(cat "$S/health" 2>/dev/null || echo healthy))" ;;
  "cp updater1:/state/job.json -")
    n=$(cat "$S/reads" 2>/dev/null || echo 0); echo $((n + 1)) >"$S/reads"
    [ ! -f "$S/record-$n" ] || cp "$S/record-$n" "$S/job.json"
    [ ! -f "$S/cp-fails" ] || { cat "$S/cp-fails" >&2; [ ! -f "$S/cp-fails-once" ] || rm "$S/cp-fails"; exit 1; }
    [ -f "$S/job.json" ] || { echo "Error response from daemon: Could not find the file /state/job.json in container updater1" >&2; exit 1; }
    printf 'job.json\\0\\0000100644\\0ustar\\0'; cat "$S/job.json"; printf '\\0\\0' ;;
  "ps -a --filter label=app.kaeso.updater.runner=upd_1 --format {{.ID}} {{.State}}") [ ! -f "$S/runner" ] || { echo "runner1 $(cat "$S/runner")"; rm "$S/runner"; } ;;
  "cp updater1:/maintenance/active -") [ -f "$S/flag" ] ;;
  "ps -a --filter label=com.docker.compose.project=kaeso --filter label=com.docker.compose.service=gateway --format {{.State}}|{{.Image}}|{{.Label \\"org.opencontainers.image.version\\"}}|{{.Status}}")
    cat "$S/gateways" 2>/dev/null || : ;;
  "compose up -d --no-recreate --wait --wait-timeout 300 "*) [ ! -f "$S/no-database" ] ;;
  "compose exec -T postgres psql -U postgres -d kaeso -tAc SELECT max(version) FROM _sqlx_migrations") cat "$S/postgres" ;;
  "compose exec -T clickhouse sh -c "*"SELECT max(version) FROM kaeso_migrations"*) cat "$S/clickhouse" ;;
  "compose logs --no-log-prefix --tail 15 gateway") cat "$S/gateway-log" 2>/dev/null || : ;;
  "stop updater1")
    [ ! -f "$S/stop-fails" ] || { rm "$S/stop-fails"; echo exited >"$S/updater"; echo "Error response from daemon: No such container: updater1" >&2; exit 1; }
    echo exited >"$S/updater"; [ ! -f "$S/on-stop" ] || mv "$S/on-stop" "$S/job.json" ;;
  "compose --profile updater config --services") if [ -f "$S/unreadable" ]; then exit 1; elif [ -f "$S/older" ]; then printf 'gateway\\nupdater\\ndocker-proxy\\n'; else printf 'gateway\\nupdater\\nupdater-init\\ndocker-proxy\\ndocker-filter\\n'; fi ;;
  "compose --profile updater rm --stop --force updater"*)
    case "$*" in *docker-filter*) [ ! -f "$S/older" ] || { echo "no such service: docker-filter" >&2; exit 1; } ;; esac
    rm "$S/updater"; touch "$S/no-profile" ;;
  "start updater1" | "compose up -d --no-recreate updater")
    [ ! -f "$S/broken" ] || exit 1
    [ ! -f "$S/slow-start" ] || sleep 1
    echo running >"$S/updater"; [ ! -f "$S/on-start" ] || mv "$S/on-start" "$S/job.json" ;;
  "compose run --rm --no-deps -T --user 65532:65532 updater-init sh -c "*)
    for script in "$@"; do :; done
    sh -c "$(printf '%s' "$script" | sed -e "s#/state#$S#" -e "s#/maintenance/active#$S/flag#" -e "s#/kaeso/compose.yaml#$PWD/compose.yaml#")" ;;
  "compose config --services") [ ! -f "$S/with-caddy" ] || printf 'caddy\\ncaddy-init\\n'; printf 'gateway\\nconsole\\n'; [ ! -f "$S/clickhouse" ] || echo clickhouse; [ ! -f "$S/tunnel" ] || echo tunnel; [ -f "$S/no-profile" ] || printf 'updater\\nupdater-init\\ndocker-proxy\\ndocker-filter\\n' ;;
  "compose logs --no-log-prefix --tail 200 caddy") cat "$S/caddy-log" 2>/dev/null || : ;;
  "volume ls -q --filter name=kaeso_updater") echo kaeso_updater ;;
  "compose rm --stop --force "*) rm "$S/taken-out" ;;
  "inspect --format {{index .Config.Labels \\"com.docker.compose.service\\"}} t1") echo tunnel ;;
  "compose up -d --wait --wait-timeout 900 updater")
    ! grep -q unhealthy "$S/proxy" 2>/dev/null || { echo "dependency failed to start: container kaeso-docker-proxy-1 is unhealthy" >&2; exit 1; }
    echo running >"$S/updater" ;;
  "compose up "*)
    [ ! -f "$S/up-hangs" ] || { touch "$S/upping"; exec sleep 60; }
    ! grep -qE ' [0-9a-f]{12}_' "$S/containers" 2>/dev/null || { echo "dependency failed to start: container has no healthcheck configured" >&2; exit 1; }
    [ ! -f "$S/up-fails" ] || { cat "$S/up-fails" >&2; exit 1; }
    [ ! -f "$S/taken-out" ] || { echo "Error response from daemon: container c1 is not connected to the network kaeso_edge" >&2; exit 1; }
    case "$*" in *caddy*) ;; *) [ ! -f "$S/network-in-use" ] || { touch "$S/taken-out"; echo "network kaeso_edge has active endpoints" >&2; exit 1; }
      [ ! -f "$S/network-kept" ] || { touch "$S/taken-out"; echo 'level=warning msg="network \\"kaeso_edge\\" config has changed but it is still used by caddy, outside the current service selection: not recreated."' >&2; } ;; esac
    case "$*" in *tunnel*) echo "Error response from daemon: container t1 is not connected to the network kaeso_edge" >&2; exit 1 ;; esac
    sed -n 's/^ *image: \\(.*kaeso-gateway.*\\)/\\1/p' compose.yaml >"$S/started" ;;
  "ps -a --filter label=com.docker.compose.project=kaeso --format {{.State}} {{.ID}} {{.Names}} {{.Label \\"com.docker.compose.service\\"}}") cat "$S/containers" 2>/dev/null || : ;;
  "ps --filter label=com.docker.compose.project=kaeso --filter label=com.docker.compose.service=docker-proxy --format {{.ID}} {{.Status}}") cat "$S/proxy" 2>/dev/null || : ;;
  "ps -q --filter label=com.docker.compose.project=kaeso --filter label=com.docker.compose.service=docker-filter") cat "$S/filter" 2>/dev/null || : ;;
  "stop proxy1") rm "$S/proxy" ;;
  "stop c"[0-9]) ;;
  "rename c"[0-9]*) sed "s/ $2 [^ ]* / $2 $3 /" "$S/containers" >"$S/containers.new"; mv "$S/containers.new" "$S/containers" ;;
  "rm c"[0-9])
    [ ! -f "$S/rm-fails" ] || { echo "Error response from daemon: device or resource busy" >&2; exit 1; }
    sed "/ $2 /d" "$S/containers" >"$S/containers.new"; mv "$S/containers.new" "$S/containers" ;;
  "compose ps -a --format {{.Service}}|{{.State}}|{{.Health}}|{{.ExitCode}}") ;;"""
OTHERS_UP = "compose up -d --wait --wait-timeout 900 gateway console"
UPDATER_UP = "compose up -d --wait --wait-timeout 900 updater"


def record(state: str, step: str = "migrating", to: str = "40.7.0", detail: str | None = None, **more: str | bool) -> str:
    job = {"id": "upd_1", "from": "40.6.0", "to": to, "state": state, "step": step, "reason": None, "detail": detail,
           "started_at": "2026-12-22T03:38:35.1Z", "finished_at": None}
    return json.dumps({"job": job, "switched": [], **more}, indent=2)


class WithUpdater(NamedTuple):
    work: Path
    state: Path
    env: dict[str, str]

    def start(self, *args: str) -> subprocess.Popen:
        return subprocess.Popen(
            ["sh", str(SCRIPT), "--dir", str(self.work), "--no-open", *args],
            env={**os.environ, **self.env}, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, start_new_session=True,
        )

    def run(self, *args: str) -> subprocess.CompletedProcess:
        started = self.start(*args)
        out, err = started.communicate(timeout=60)
        return subprocess.CompletedProcess(started.args, started.returncode, out, err)

    def calls(self) -> list[str]:
        calls = self.state / "calls"
        return calls.read_text().splitlines() if calls.exists() else []

    def updater(self) -> str:
        return (self.state / "updater").read_text().strip()


@pytest.fixture
def with_updater(tmp_path) -> WithUpdater:
    """An install on 40.6.0 whose updater runs, with 40.7.0 released."""
    install = an_install(tmp_path, "40.6.0")
    (install / "compose.yaml").write_text(compose_with_console("40.6.0"))
    # The token may as well be in a file that compose.override.yaml names.
    (install / ".env").write_text("KAESO_DOMAIN=:80\nKAESO_PUBLIC_URL=http://localhost\nEDGE_SUBNET=172.31.83.0/24\nCOMPOSE_PROFILES=updater\n")
    (install / "compose.override.yaml").write_text("services: { updater: { environment: { KAESO_UPDATER_TOKEN_FILE: /run/secrets/updater_token } } }\n")
    (install / "master-keys").write_text("kept\n")
    release_dir(tmp_path, "40.7.0", compose_with_console("40.7.0"), latest=True)
    state = tmp_path / "state"
    state.mkdir()
    (state / "pulled").write_text("".join(f"{line.split('image: ')[1]}\n" for line in compose_with_console("40.6.0").splitlines() if "image: " in line))
    (state / "started").write_text(gateway_image("40.6.0") + "\n")
    (state / "updater").write_text("running\n")
    knows(tmp_path, "40.6.0", "20260101000000_first", "0001_first")
    knows(tmp_path, "40.7.0", "20260201000000_second", "0002_second")
    (state / "postgres").write_text("20260101000000\n")
    env = {**docker_for_updates(tmp_path, state, UPDATER), "KAESO_RELEASES_URL": (tmp_path / "releases").as_uri(), "COMPOSE_PROJECT_NAME": "kaeso"}
    return WithUpdater(install, state, env)


def set_aside(install: WithUpdater) -> bool:
    """The updater goes on only with an update whose record says that it runs."""
    job = json.loads((install.state / "job.json").read_text())["job"]
    return job["state"] == "failed" and job["set_aside"] is True


def stood_still(install: WithUpdater, change: str) -> None:
    """The updater was stopped before this change and started only after it."""
    calls = install.calls()
    changed = calls.index(change)
    stopped = max((i for i, call in enumerate(calls[:changed]) if call == "stop updater1"), default=None)
    assert stopped is not None, calls
    assert not {"start updater1", UPDATER_UP} & set(calls[stopped:changed]), calls


@pytest.mark.parametrize("args", [["--update"], []], ids=["update", "plain"])
def test_the_updater_stands_still_while_the_installer_changes_the_install(args, with_updater):
    (with_updater.state / "job.json").write_text(record("succeeded", "online", to="40.6.0"))
    ran = with_updater.run(*args)
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "waiting" not in ran.stdout
    stood_still(with_updater, OTHERS_UP)
    calls = with_updater.calls()
    assert calls.index(UPDATER_UP) > calls.index(OTHERS_UP), "the updater starts last"
    assert "start updater1" not in calls
    assert with_updater.updater() == "running"


def test_caddy_answers_until_the_new_gateway_runs(with_updater):
    (with_updater.state / "with-caddy").touch()
    result = with_updater.run("--update")
    assert result.returncode == 0, result.stdout + result.stderr
    ups = [call for call in with_updater.calls() if call.startswith("compose up -d ")]
    assert ups == [OTHERS_UP, "compose up -d --no-deps --wait --wait-timeout 900 caddy caddy-init", UPDATER_UP]


@pytest.mark.parametrize("compose", ["network-in-use", "network-kept"])
def test_a_network_caddy_is_still_in_is_replaced_together_with_caddy(with_updater, compose):
    (with_updater.state / "with-caddy").touch()
    (with_updater.state / compose).touch()
    result = with_updater.run()
    assert result.returncode == 0, result.stdout + result.stderr
    ups = [call for call in with_updater.calls() if call.startswith(("compose up -d ", "compose rm "))]
    assert ups == [OTHERS_UP, "compose rm --stop --force gateway console caddy caddy-init", f"{OTHERS_UP} caddy caddy-init", UPDATER_UP]


def test_a_service_somebody_added_to_a_changed_network_is_named_and_kept(with_updater):
    """A new container of it would start without the anonymous volumes of the old one."""
    for state in ("with-caddy", "network-in-use", "tunnel"):
        (with_updater.state / state).touch()
    result = with_updater.run()
    assert result.returncode != 0
    assert "network kaeso_edge changed, and the service tunnel," in result.stderr, result.stderr
    assert "docker compose rm --stop tunnel, and run the installer again" in result.stderr
    removed = [call for call in with_updater.calls() if call.startswith(("compose rm ", "compose down"))]
    assert removed == ["compose rm --stop --force gateway console caddy caddy-init"]


def test_a_start_that_was_cut_off_in_a_changed_network_goes_on(with_updater):
    (with_updater.state / "with-caddy").touch()
    (with_updater.state / "taken-out").touch()
    result = with_updater.run()
    assert result.returncode == 0, result.stdout + result.stderr


def test_the_installer_waits_for_an_update_and_ends_well_when_it_installed_the_release(with_updater):
    (with_updater.state / "job.json").write_text(record("running"))
    (with_updater.state / "record-1").write_text(record("succeeded", "online"))
    (with_updater.state / "runner").write_text("running\n")
    # What the updater did by then.
    (with_updater.work / "compose.yaml").write_text(compose_with_console("40.7.0"))
    (with_updater.state / "started").write_text(gateway_image("40.7.0") + "\n")
    ran = with_updater.run("--update")
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "The updater is installing Kaeso 40.7.0 right now; waiting until it is done\nUpdater: updating the database\n" in ran.stdout
    assert "Kaeso 40.7.0 is installed in" in ran.stdout
    assert "didn't end well" not in ran.stderr
    assert not (with_updater.work / "compose.yaml.previous").exists()
    assert with_updater.updater() == "running"


def test_the_installer_goes_on_after_an_update_that_did_not_work_out(with_updater):
    (with_updater.state / "job.json").write_text(record("running", "switching"))
    (with_updater.state / "record-1").write_text(record("rolled_back", "switching", detail='it says {"state": "running"}'))
    ran = with_updater.run("--update")
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "The updater's update to Kaeso 40.7.0 didn't end well; Instance > Updates in the console says why." in ran.stderr
    assert "from 40.6.0 to 40.7.0" in ran.stdout
    stood_still(with_updater, OTHERS_UP)


def test_the_installer_waits_for_an_update_that_began_while_it_stopped_the_updater(with_updater):
    (with_updater.state / "on-stop").write_text(record("running", "verifying"))
    (with_updater.state / "on-start").write_text(record("failed", "verifying"))
    ran = with_updater.run("--update")
    assert ran.returncode == 0, ran.stdout + ran.stderr
    calls = with_updater.calls()
    assert [call for call in calls if call in ("stop updater1", "start updater1", OTHERS_UP, UPDATER_UP)] == [
        "stop updater1", "stop updater1", "start updater1", "stop updater1", OTHERS_UP, UPDATER_UP,
    ]


def test_an_updater_that_died_in_an_update_gets_to_end_it(with_updater):
    (with_updater.state / "updater").write_text("exited\n")
    (with_updater.state / "job.json").write_text(record("running"))
    (with_updater.state / "on-start").write_text(record("rolled_back"))
    ran = with_updater.run("--update")
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "The updater stopped while it installed Kaeso 40.7.0; starting it again, so it finishes or undoes that." in ran.stderr
    assert "set aside" not in ran.stderr
    stood_still(with_updater, OTHERS_UP)
    assert with_updater.updater() == "running"


@pytest.mark.parametrize(("applying", "step", "release"), [("written", "downloading", "40.6.0"), ("starting", "migrating", "40.7.0")])
def test_the_installer_sets_aside_an_update_nobody_can_end_with_the_compose_file_it_wrote(applying, step, release, with_updater):
    (with_updater.state / "updater").write_text("exited\n")
    (with_updater.state / "broken").touch()
    (with_updater.state / "flag").touch()
    (with_updater.state / "job.json").write_text(record("running", step, applying=applying))
    (with_updater.state / "compose.yaml.previous").write_text(compose_with_console("40.6.0"))
    (with_updater.work / "compose.yaml").write_text(compose_with_console("40.7.0"))
    ran = with_updater.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "The updater never finished installing Kaeso 40.7.0, so its update is set aside." in ran.stderr
    assert set_aside(with_updater) and not (with_updater.state / "flag").exists()
    assert (with_updater.work / "compose.yaml").read_text() == compose_with_console(release)
    assert with_updater.updater() == "running"


def test_a_container_the_updater_made_but_did_not_start_yet_is_not_missed(with_updater):
    (with_updater.state / "job.json").write_text(record("succeeded", "online", to="40.6.0"))
    (with_updater.state / "runner").write_text("created\n")
    ran = with_updater.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    calls = with_updater.calls()
    looks = [i for i, call in enumerate(calls) if call.startswith("ps -a --filter label=app.kaeso.updater.runner")]
    assert calls.index("stop updater1") > looks[1], "it looked again before it stopped the updater"


def test_an_install_without_containers_starts_without_the_update_its_updater_was_in(with_updater):
    (with_updater.state / "updater").unlink()
    (with_updater.state / "job.json").write_text(record("running"))
    # The update had written its compose.yaml and nothing else.
    (with_updater.state / "job.json").write_text(record("running", "downloading", to="40.8.0", applying="written"))
    (with_updater.state / "compose.yaml.previous").write_text(compose_with_console("40.6.0"))
    (with_updater.work / "compose.yaml").write_text(compose_with_console("40.8.0"))
    ran = with_updater.run("--update")
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "from 40.6.0 to 40.7.0" in ran.stdout
    assert (with_updater.work / "compose.yaml").read_text() == compose_with_console("40.7.0")
    assert set_aside(with_updater), "the updater would undo what the installer started"
    assert "stop updater1" not in with_updater.calls()


@pytest.mark.parametrize(("health", "ticks"), [("healthy", 1300), ("health: starting", 50)], ids=["stuck", "restarting"])
def test_an_update_that_never_ends_is_set_aside(health, ticks, with_updater):
    (with_updater.state / "job.json").write_text(record("running"))
    (with_updater.state / "health").write_text(health)
    clock = with_updater.state / "clock"
    clock.write_text("1000\n")
    stub(with_updater.state.parent, "date", f'n=$(cat "{clock}"); echo $((n + {ticks})) >"{clock}"; echo "$n"')
    ran = with_updater.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "so its update is set aside" in ran.stderr
    assert "didn't end well" not in ran.stderr
    stood_still(with_updater, OTHERS_UP)
    if ticks == 1300:
        told = [line for line in ran.stdout.splitlines() if line.startswith("Updater: ")]
        assert told[:3] == ["Updater: updating the database", "Updater: updating the database; waiting for 21 min now", "Updater: updating the database; waiting for 43 min now"]


@pytest.mark.parametrize("file", ["offline", "up-fails"])
def test_the_updater_runs_again_after_an_installer_that_failed(file, with_updater):
    (with_updater.state / file).write_text("dependency failed to start: container kaeso-gateway-1 is unhealthy\n")
    ran = with_updater.run("--update")
    assert ran.returncode == 1, ran.stdout + ran.stderr
    assert "stop updater1" in with_updater.calls()
    assert with_updater.updater() == "running"


@pytest.mark.parametrize("sent", [signal.SIGINT, signal.SIGTERM, signal.SIGHUP])
def test_the_updater_runs_again_after_an_installer_that_was_stopped(sent, with_updater):
    (with_updater.state / "up-hangs").touch()
    running = with_updater.start("--update")
    deadline = time.monotonic() + 30
    while not (with_updater.state / "upping").exists():
        assert time.monotonic() < deadline and running.poll() is None
        time.sleep(0.05)
    assert with_updater.updater() == "exited"
    # Ctrl+C reaches the whole process group.
    os.killpg(running.pid, sent)
    running.communicate(timeout=30)
    assert running.returncode == 128 + sent
    assert with_updater.updater() == "running"


def test_the_installer_changes_nothing_while_docker_cannot_say_what_the_updater_does(with_updater):
    (with_updater.state / "cp-fails").write_text("Error response from daemon: i/o timeout\n")
    before = (with_updater.work / "compose.yaml").read_text()
    ran = with_updater.run("--update")
    assert ran.returncode == 1
    assert "i/o timeout" in ran.stderr
    assert "Docker couldn't say whether the updater is installing a release, so nothing was changed." in ran.stderr
    assert (with_updater.work / "compose.yaml").read_text() == before
    assert "stop updater1" not in with_updater.calls()


LEFT = """created c1 499506a0bbcd_kaeso-console-1 console
running c2 kaeso-console-1 console
exited c3 kaeso-console-1-previous console
running c4 nightly-previous backup
exited c5 kaeso-gateway-1-previous gateway
running c6 0a1b2c3d4e5f_kaeso-gateway-1 gateway
"""


@pytest.mark.parametrize("proxy", ["proxy1 Up 2 minutes (unhealthy)", "proxy1 Up 2 minutes (healthy)"], ids=["unhealthy", "without-its-filter"])
def test_running_the_installer_again_repairs_an_install_an_update_left_halfway(proxy, with_updater):
    (with_updater.state / "containers").write_text(LEFT)
    (with_updater.state / "proxy").write_text(proxy + "\n")
    ran = with_updater.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    for name in ("499506a0bbcd_kaeso-console-1", "kaeso-console-1-previous", "kaeso-gateway-1-previous"):
        assert f"Removing {name}, which an update that broke off left behind." in ran.stderr
    assert "Renaming 0a1b2c3d4e5f_kaeso-gateway-1 to kaeso-gateway-1, which an update that broke off didn't get to." in ran.stderr
    assert (with_updater.state / "containers").read_text().splitlines() == [
        "running c2 kaeso-console-1 console", "running c4 nightly-previous backup", "running c6 kaeso-gateway-1 gateway",
    ], "a service's only container keeps what it holds"
    calls = with_updater.calls()
    assert calls.index("rm c1") < calls.index(OTHERS_UP) < calls.index("stop proxy1") < calls.index(UPDATER_UP)
    assert not any("volume rm" in call or call.startswith("compose down") for call in calls)


def test_a_proxy_that_works_is_left_as_it_is(with_updater):
    (with_updater.state / "proxy").write_text("proxy1 Up 2 minutes (healthy)\n")
    (with_updater.state / "filter").write_text("filter1\n")
    assert with_updater.run().returncode == 0
    assert "stop proxy1" not in with_updater.calls()


def test_a_left_over_container_that_cannot_be_removed_is_named(with_updater):
    (with_updater.state / "containers").write_text(LEFT)
    (with_updater.state / "rm-fails").touch()
    ran = with_updater.run()
    assert ran.returncode == 1
    assert "The container 499506a0bbcd_kaeso-console-1 couldn't be removed. Remove it with docker rm -f 499506a0bbcd_kaeso-console-1" in ran.stderr
    assert OTHERS_UP not in with_updater.calls()
    assert with_updater.updater() == "running"


def test_an_updater_that_is_replaced_between_two_looks_is_looked_for_again(with_updater):
    for file in ("cp-fails", "cp-fails-once", "stop-fails"):
        (with_updater.state / file).write_text("Error response from daemon: No such container: updater1\n")
    ran = with_updater.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "No such container" not in ran.stderr
    assert with_updater.calls().count("cp updater1:/state/job.json -") == 3
    stood_still(with_updater, OTHERS_UP)


def test_ctrl_c_while_a_failed_installer_starts_the_updater_again_changes_nothing(with_updater):
    (with_updater.state / "up-fails").write_text("dependency failed to start: container kaeso-gateway-1 is unhealthy\n")
    (with_updater.state / "slow-start").touch()
    running = with_updater.start("--update")
    deadline = time.monotonic() + 30
    while "start updater1" not in with_updater.calls():
        assert time.monotonic() < deadline and running.poll() is None
        time.sleep(0.05)
    os.killpg(running.pid, signal.SIGINT)
    running.communicate(timeout=30)
    assert running.returncode == 1
    assert with_updater.updater() == "running"


def test_the_updater_runs_again_after_a_terminal_that_closed(with_updater):
    """Every program in it gets SIGHUP twice, from the shell and from the system."""
    (with_updater.state / "up-hangs").touch()
    (with_updater.state / "slow-start").touch()
    running = with_updater.start("--update")
    deadline = time.monotonic() + 30
    while not (with_updater.state / "upping").exists():
        assert time.monotonic() < deadline and running.poll() is None
        time.sleep(0.05)
    for _ in range(2):
        os.killpg(running.pid, signal.SIGHUP)
        time.sleep(0.2)
    running.communicate(timeout=30)
    assert running.returncode == 128 + signal.SIGHUP
    assert with_updater.updater() == "running"


BY_UPDATER = "ghcr.io/logicplanes/kaeso-gateway@sha256:" + "a" * 64
ON = "Kaeso went on to 40.7.0 already, and 40.6.0 can't take over its data any more, so it goes on with 40.7.0."


def knows(tmp_path: Path, version: str, postgres: str, clickhouse: str) -> None:
    """The last migrations a release's manifest names."""
    path = tmp_path / "releases" / "download" / f"v{version}" / "release.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    manifest = json.loads(path.read_text()) if path.exists() else {"schema": 1, "version": version}
    path.write_text(json.dumps({**manifest, "migrations": {"postgres": postgres, "clickhouse": clickhouse}}, indent=2))


@pytest.fixture
def gone_on(with_updater) -> WithUpdater:
    """compose.yaml names 40.6.0, and the updater's update to 40.7.0 broke off after its gateway ran."""
    (with_updater.state / "job.json").write_text(record("rollback_failed", migrates=True))
    (with_updater.state / "postgres").write_text("20260201000000\n")
    (with_updater.state / "clickhouse").write_text("2\n")
    return with_updater


@pytest.mark.parametrize(
    ("gateways", "postgres", "clickhouse", "goes_on"),
    [
        (f"running|{BY_UPDATER}|40.7.0|Up 1 minute (healthy)", "20260201000000", "2", True),
        (f"exited|{BY_UPDATER}|40.7.0|Exited (0) 1 minute ago", "20260201000000", "1", True),
        ("", "20260201000000", "1", True),
        ("", "20260101000000", "2", False),
        ("", "20260101000000", "1", False),
        (f"running|{gateway_image('40.6.0')}|40.6.0|Up 1 minute (healthy)", "20260201000000", "2", False),
        ("exited|kaeso-gateway:ci|dev|Exited (0) 1 minute ago", "20260101000000", "1", False),
    ],
    ids=["runs", "ended", "postgres", "backup-of-postgres-alone", "backup-restored", "older-one-serves", "own-build"],
)
def test_a_second_run_never_goes_back_behind_a_release_that_changed_the_database(gateways, postgres, clickhouse, goes_on, gone_on):
    for file, content in (("gateways", gateways), ("postgres", postgres), ("clickhouse", clickhouse)):
        (gone_on.state / file).write_text(f"{content}\n")
    ran = gone_on.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert (ON in ran.stderr) is goes_on
    assert ("from 40.6.0 to 40.7.0" in ran.stdout) is goes_on
    assert (gone_on.work / "compose.yaml").read_text() == compose_with_console("40.7.0" if goes_on else "40.6.0")


@pytest.fixture
def put_back(with_updater, tmp_path) -> WithUpdater:
    """40.7.0 runs, whose update ended well, and somebody put the compose.yaml of 40.6.0 back since. No migration lies
    between the two."""
    knows(tmp_path, "40.7.0", "20260101000000_first", "0001_first")
    (with_updater.state / "gateways").write_text(f"running|{BY_UPDATER}|40.7.0|Up 1 minute (healthy)\n")
    (with_updater.state / "job.json").write_text(record("succeeded", "online", migrates=False))
    (with_updater.state / "clickhouse").write_text("1\n")
    return with_updater


def test_an_older_compose_file_beside_a_newer_gateway_is_started_when_the_databases_allow_it(put_back):
    ran = put_back.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "can't take over its data" not in ran.stderr
    assert "Kaeso 40.7.0 runs here, but compose.yaml names 40.6.0. Its data still fits 40.6.0, so it goes back to 40.6.0." in ran.stderr
    assert "--update --version 40.7.0" in ran.stderr, "it says how to stay"
    assert (put_back.work / "compose.yaml").read_text() == compose_with_console("40.6.0")
    assert any(call.startswith(OTHERS_UP) for call in put_back.calls())


@pytest.mark.parametrize("database", ["postgres", "clickhouse"])
def test_an_older_compose_file_never_starts_on_databases_a_later_release_migrated(database, put_back, tmp_path):
    migrations = {"postgres": "20260101000000_first", "clickhouse": "0001_first"} | {database: {"postgres": "20260201000000_second", "clickhouse": "0002_second"}[database]}
    knows(tmp_path, "40.7.0", **migrations)
    (put_back.state / database).write_text({"postgres": "20260201000000\n", "clickhouse": "2\n"}[database])
    ran = put_back.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert ON in ran.stderr
    assert (put_back.work / "compose.yaml").read_text() == compose_with_console("40.7.0")


@pytest.mark.parametrize("why", ["database", "manifest", "migrating", "healthy-but-not-done", "clickhouse-elsewhere"])
def test_going_on_says_only_what_is_known(why, put_back, tmp_path):
    if why == "database":
        (put_back.state / "no-database").touch()
    elif why == "manifest":
        (tmp_path / "releases" / "download" / "v40.6.0" / "release.json").unlink()
    elif why == "healthy-but-not-done":
        # ClickHouse is migrated in the background, once the gateway answers.
        knows(tmp_path, "40.7.0", "20260101000000_first", "0002_second")
    elif why == "clickhouse-elsewhere":
        knows(tmp_path, "40.7.0", "20260101000000_first", "0002_second")
        (put_back.state / "clickhouse").unlink()
    else:
        knows(tmp_path, "40.7.0", "20260201000000_second", "0001_first")
        (put_back.state / "gateways").write_text(f"running|{BY_UPDATER}|40.7.0|Up 3 seconds (health: starting)\n")
    ran = put_back.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "can't take over its data" not in ran.stderr
    assert "Kaeso 40.7.0 runs here, but compose.yaml names 40.6.0. It isn't certain that 40.6.0 can still use its data, so it goes on with 40.7.0." in ran.stderr
    assert (put_back.work / "compose.yaml").read_text() == compose_with_console("40.7.0")


@pytest.mark.parametrize(
    "job",
    [
        record("succeeded", "online", migrates=False).replace('"reason": null', '"reason": "compose_unwritable"'),
        record("needs_attention", "online", detail="40.7.0 runs, but compose.yaml changed during the update", migrates=False),
        record("rollback_failed", "online", migrates=False),
    ],
    ids=["unwritten", "unwritten-and-more", "broke-off"],
)
def test_an_update_that_never_wrote_compose_yaml_is_no_way_back(job, put_back):
    (put_back.state / "job.json").write_text(job)
    ran = put_back.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "The update to Kaeso 40.7.0 runs here but didn't get into compose.yaml, which still names 40.6.0, so it goes on with 40.7.0." in ran.stderr
    assert (put_back.work / "compose.yaml").read_text() == compose_with_console("40.7.0")


@pytest.mark.parametrize(
    "job",
    [
        record("needs_attention", migrates=False, applying="starting"),
        record("needs_attention", "online", detail="kaeso-gateway-1-previous could not be removed", migrates=False),
    ],
    ids=["applied-a-file", "left-a-container"],
)
def test_an_update_that_wrote_compose_yaml_before_it_failed_does_not_hold_a_person_back(job, put_back):
    (put_back.state / "job.json").write_text(job)
    ran = put_back.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "so it goes back to 40.6.0." in ran.stderr


def test_a_release_that_changed_only_clickhouse_counts_there(gone_on, tmp_path):
    knows(tmp_path, "40.7.0", "20260101000000_first", "0002_second")
    (gone_on.state / "postgres").write_text("20260101000000\n")
    ran = gone_on.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert ON in ran.stderr


@pytest.mark.parametrize(("postgres", "goes_on"), [("20260201000000", True), ("20260101000000", False)], ids=["newer", "backup-since"])
def test_a_gateway_that_says_its_data_is_newer_counts_when_the_record_ended_early(postgres, goes_on, gone_on):
    """`docker compose up -d` typed during the update started 40.6.0 again, so its record ended at an early step."""
    (gone_on.state / "job.json").write_text(record("rollback_failed", "switching", migrates=True))
    (gone_on.state / "gateways").write_text(f"restarting|{gateway_image('40.6.0')}|40.6.0|Restarting (1) 5 seconds ago\n")
    (gone_on.state / "gateway-log").write_text("Error: PostgreSQL migrations: the database was migrated by a newer version of Kaeso (migration 1 is unknown to this version)\n")
    (gone_on.state / "postgres").write_text(f"{postgres}\n")
    ran = gone_on.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert (ON in ran.stderr) is goes_on
    assert (gone_on.work / "compose.yaml").read_text() == compose_with_console("40.7.0" if goes_on else "40.6.0")


def test_a_release_that_never_got_to_run_here_is_not_gone_on_with(gone_on):
    (gone_on.state / "job.json").write_text(record("failed", "verifying", migrates=True))
    (gone_on.state / "gateways").write_text(f"restarting|{gateway_image('40.6.0')}|40.6.0|Restarting (1) 5 seconds ago\n")
    (gone_on.state / "gateway-log").write_text("Error: PostgreSQL migrations: the database was migrated by a newer version of Kaeso (migration 1 is unknown to this version)\n")
    ran = gone_on.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "went on" not in ran.stderr


def test_a_downgrade_after_an_update_that_ended_well_needs_no_network(gone_on, tmp_path):
    (gone_on.state / "job.json").write_text(record("succeeded", "online"))
    (gone_on.state / "postgres").write_text("20260101000000\n")
    (tmp_path / "releases" / "download" / "v40.6.0" / "release.json").unlink()
    ran = gone_on.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "went on" not in ran.stderr


def test_a_run_that_failed_leaves_the_hint_for_the_next_one(gone_on, tmp_path):
    (gone_on.state / "updater").unlink()
    (gone_on.state / "job.json").write_text(record("running"))
    path = tmp_path / "releases" / "download" / "v40.6.0" / "release.json"
    away = path.rename(path.with_suffix(".away"))
    assert gone_on.run().returncode == 1
    assert set_aside(gone_on)
    away.rename(path)
    ran = gone_on.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert ON in ran.stderr


def test_a_mark_the_databases_answered_is_not_asked_about_again(gone_on, tmp_path):
    (gone_on.state / "updater").unlink()
    (gone_on.state / "job.json").write_text(record("running"))
    (gone_on.state / "postgres").write_text("20260101000000\n")
    assert gone_on.run().returncode == 0
    job = json.loads((gone_on.state / "job.json").read_text())["job"]
    assert job["state"] == "failed" and "set_aside" not in job
    (tmp_path / "releases" / "download" / "v40.6.0" / "release.json").unlink()
    ran = gone_on.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr


def test_settings_the_running_release_refuses_leave_everything_as_it_is(gone_on):
    (gone_on.state / "gateways").write_text(f"running|{BY_UPDATER}|40.7.0|Up 1 minute (healthy)\n")
    env = gone_on.work / ".env"
    env.write_text(env.read_text() + "KAESO_KPMR_INTERVAL=1m\n")
    for args in ([], ["--update"]):
        ran = gone_on.run(*args)
        assert ran.returncode == 1
        assert "Kaeso 40.7.0 refused this install's settings, so nothing was started or changed." in ran.stderr
        assert (gone_on.work / "compose.yaml").read_text() == compose_with_console("40.6.0")


def test_a_check_that_fails_in_an_update_does_not_blame_compose_yaml(gone_on, tmp_path):
    release_dir(tmp_path, "40.6.5", compose_with_console("40.6.5"))
    knows(tmp_path, "40.6.5", "20260101000000_first", "0001_first")
    (gone_on.state / "no-database").touch()
    ran = gone_on.run("--update", "--version", "40.6.5")
    assert ran.returncode == 1
    assert "Kaeso may have gone on to a newer release than 40.6.5 here, and that couldn't be checked" in ran.stderr
    assert "--update" not in ran.stderr


def test_a_record_of_an_update_that_changed_no_data_leaves_the_release_alone(gone_on):
    for state, step, migrates in (("rolled_back", "migrating", True), ("rollback_failed", "switching", True), ("rollback_failed", "migrating", False)):
        (gone_on.state / "job.json").write_text(record(state, step, migrates=migrates))
        ran = gone_on.run()
        assert ran.returncode == 0, ran.stdout + ran.stderr
        assert "went on" not in ran.stderr, (state, step, migrates)


@pytest.mark.parametrize("missing", ["database", "manifest"])
def test_the_installer_starts_nothing_while_it_cannot_tell_which_release_the_data_belongs_to(missing, gone_on, tmp_path):
    if missing == "database":
        (gone_on.state / "no-database").touch()
    else:
        (tmp_path / "releases" / "download" / "v40.6.0" / "release.json").unlink()
    ran = gone_on.run()
    assert ran.returncode == 1
    assert "so the installer started and changed none. Run it again with --update" in ran.stderr
    assert OTHERS_UP not in gone_on.calls()
    assert (gone_on.work / "compose.yaml").read_text() == compose_with_console("40.6.0")
    assert gone_on.updater() == "running"


def test_an_update_to_an_older_release_than_the_one_that_runs_is_refused(gone_on, tmp_path):
    (gone_on.state / "gateways").write_text(f"running|{BY_UPDATER}|40.7.0|Up 1 minute (healthy)\n")
    release_dir(tmp_path, "40.6.5", compose_with_console("40.6.5"))
    ran = gone_on.run("--update", "--version", "40.6.5")
    assert ran.returncode == 1
    assert "Kaeso went on to 40.7.0 here, which is newer than 40.6.5" in ran.stderr
    assert (gone_on.work / "compose.yaml").read_text() == compose_with_console("40.6.0")


def test_going_on_stops_at_a_release_that_asks_for_steps_by_hand(gone_on, tmp_path):
    path = tmp_path / "releases" / "download" / "v40.7.0" / "release.json"
    path.write_text(json.dumps({**json.loads(path.read_text()), "manual_since": "40.7.0"}))
    ran = gone_on.run()
    assert ran.returncode == 1
    assert "which asks for steps by hand, so nothing was changed" in ran.stderr
    assert OTHERS_UP not in gone_on.calls()


def test_a_gateway_that_refuses_newer_data_points_to_update(with_updater):
    (with_updater.state / "up-fails").write_text("dependency failed to start: container kaeso-gateway-1 is unhealthy\n")
    (with_updater.state / "gateway-log").write_text("Error: PostgreSQL migrations: the database was migrated by a newer version of Kaeso (migration 1 is unknown to this version)\n")
    ran = with_updater.run()
    assert ran.returncode == 1
    assert "Run the installer again with --update, which brings Kaeso to the newest release." in ran.stderr
    assert "Fix the cause" not in ran.stderr


def test_the_flag_of_an_update_that_ended_goes(with_updater):
    (with_updater.state / "job.json").write_text(record("needs_attention", to="40.6.0"))
    (with_updater.state / "flag").touch()
    ran = with_updater.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert not (with_updater.state / "flag").exists()


@pytest.mark.parametrize(("code", "answers"), [(0, True), (22, False)])
def test_the_installer_ends_well_only_when_kaeso_answers(code, answers, tmp_path):
    env = {
        **stub(tmp_path, "docker", '[ "$*" = "compose port caddy 80" ] && echo 127.0.0.1:18080'),
        **stub(tmp_path, "sleep", ""),
        **stub(tmp_path, "curl", f'echo "$*" >>"{tmp_path}/asked"; exit {code}'),
    }
    result = run_part("domain=:80; answers", tmp_path, env)
    assert (result.returncode == 0) is answers
    assert "http://localhost:18080/platform/v1/auth/methods" in (tmp_path / "asked").read_text()


@pytest.mark.parametrize(
    ("published", "asked"),
    [
        ("10.0.0.5:80", ["localhost:80:10.0.0.5"]),
        ("0.0.0.0:8080", ["localhost:8080:127.0.0.1", "localhost:8080:[::1]"]),
        ("[::]:8080", ["localhost:8080:127.0.0.1", "localhost:8080:[::1]"]),
        (":::8080", ["localhost:8080:127.0.0.1", "localhost:8080:[::1]"]),
        ("[::1]:8080", ["localhost:8080:[::1]"]),
        ("10.0.0.5:80\n[2001:db8::1]:81", ["localhost:80:10.0.0.5", "localhost:81:[2001:db8::1]"]),
        ("0.0.0.0:0", []),
        (":0", []),
        ("", []),
        ("no port 80/tcp for container kaeso-caddy-1", []),
    ],
    ids=["own-address", "every-address", "every-ipv6", "bare-ipv6", "ipv6", "two", "not-published", "bare-zero", "none", "words"],
)
def test_kaeso_is_asked_where_docker_publishes_it(published, asked, tmp_path):
    (tmp_path / "port").write_text(published + "\n")
    env = {
        **stub(tmp_path, "docker", f'cat "{tmp_path}/port"'),
        **stub(tmp_path, "curl", f'while [ "$1" != --resolve ]; do shift; done; echo "$2" >>"{tmp_path}/asked"; exit 7'),
        **stub(tmp_path, "sleep", ""),
    }
    result = run_part("domain=:80; answers", tmp_path, env)
    assert (result.returncode == 0) is (not asked), "an address that can't be read is no failure"
    calls = (tmp_path / "asked").read_text().splitlines() if asked else []
    assert calls[: len(asked)] == asked


@pytest.fixture
def on_a_domain(with_updater, tmp_path) -> WithUpdater:
    """An install on kaeso.example.com. The files `verified` and `unverified` hold how curl ends when it asks Caddy with and
    without checking the certificate, and `no-dns` says that the domain doesn't resolve."""
    env = with_updater.work / ".env"
    env.write_text(env.read_text().replace("KAESO_DOMAIN=:80\nKAESO_PUBLIC_URL=http://localhost\n", "KAESO_DOMAIN=kaeso.example.com\n"))
    (with_updater.state / "port").write_text("0.0.0.0:443\n[::]:443\n")
    state = with_updater.state
    stub(tmp_path, "sleep", "")
    stub(tmp_path, "getent", f'[ ! -f "{state}/no-dns" ]')
    stub(tmp_path, "curl", f'''echo "$*" >>"{state}/asked"
case "$*" in *"[::1]"*) exit 7 ;; -gfsSk*|*" -k "*) exit "$(cat "{state}/unverified")" ;; *) exit "$(cat "{state}/verified")" ;; esac''')
    return with_updater


def caddy(install: WithUpdater, verified: int, unverified: int, error: str = "") -> None:
    (install.state / "verified").write_text(str(verified))
    (install.state / "unverified").write_text(str(unverified))
    refused = {"level": "error", "ts": time.time() - 200, "logger": "tls.obtain", "msg": "could not get certificate from issuer", "identifier": "kaeso.example.com", "error": error}
    another = {**refused, "error": "[kaeso.example.com] authorization took too long"}
    lines = "".join(json.dumps(line, separators=(",", ":")) + "\n" for line in ([refused, another] if "acme:error" in error else [refused]))
    (install.state / "caddy-log").write_text(lines if error else "")


def test_a_domain_that_works_is_said_to(on_a_domain):
    caddy(on_a_domain, 0, 0)
    ran = on_a_domain.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "Kaeso is running at https://kaeso.example.com" in ran.stdout
    assert "doesn't reach it" not in ran.stdout + ran.stderr
    asked = (on_a_domain.state / "asked").read_text()
    assert "--resolve kaeso.example.com:443:127.0.0.1 https://kaeso.example.com:443/platform/v1/auth/methods" in asked


@pytest.mark.parametrize(
    ("verified", "unverified", "gateway_down"),
    [(22, 22, False), (60, 22, False), (35, 35, True)],
    ids=["behind-its-certificate", "behind-another-certificate", "without-a-certificate"],
)
def test_a_kaeso_that_does_not_answer_on_a_domain_is_a_failure(verified, unverified, gateway_down, on_a_domain):
    caddy(on_a_domain, verified, unverified)
    if gateway_down:
        (on_a_domain.state / "gateway-down").touch()
    ran = on_a_domain.run()
    assert ran.returncode == 1, ran.stdout + ran.stderr
    assert "Kaeso's services run, but Kaeso doesn't answer. docker compose logs caddy gateway in" in ran.stderr
    assert "Kaeso is running" not in ran.stdout
    assert "certificate" not in ran.stderr


BLOCKED = "HTTP 400 urn:ietf:params:acme:error:connection - 203.0.113.7: Timeout during connect (likely firewall problem)"
NO_RECORD = "HTTP 400 urn:ietf:params:acme:error:dns - DNS problem: NXDOMAIN looking up A for kaeso.example.com - check that a DNS record exists for this domain"
ELSEWHERE = "HTTP 403 urn:ietf:params:acme:error:unauthorized - 203.0.113.9: Invalid response from http://kaeso.example.com/.well-known/acme-challenge/x: 404"
OFFLINE = 'registering account [] with server: provisioning client: performing request: Get "https://acme.example.com/directory": i/o timeout'
UNSURE = "HTTP 400 urn:ietf:params:acme:error:dns - DNS problem: SERVFAIL looking up CAA for kaeso.example.com - the domain's nameservers may be malfunctioning"
LIMITED = "HTTP 429 urn:ietf:params:acme:error:rateLimited - too many certificates already issued"


@pytest.mark.parametrize(
    ("verified", "error", "no_dns", "why", "check"),
    [
        (35, NO_RECORD, True, "this machine finds no DNS record for it", "nslookup kaeso.example.com"),
        (35, NO_RECORD, False, "it has no DNS record", "nslookup kaeso.example.com"),
        (35, UNSURE, False, "the certificate authority couldn't look up its DNS record", "nslookup kaeso.example.com"),
        (35, BLOCKED, False, "a firewall blocks port 80 or 443", "curl -I http://kaeso.example.com"),
        (35, ELSEWHERE, False, "another server answers there", "nslookup kaeso.example.com"),
        (35, LIMITED, False, "Caddy has no certificate for it", "docker compose logs caddy"),
        (35, "", False, "Caddy has no certificate for it", "docker compose logs caddy"),
        (35, OFFLINE, False, "Caddy can't connect to the certificate authority", "open connections to the internet on port 443"),
        (7, "", False, "port 443 doesn't answer on this machine", "docker compose ps caddy"),
    ],
    ids=["dns", "dns-only-there", "dns-servers", "firewall", "elsewhere", "limited", "pending", "authority-unreachable", "closed"],
)
def test_a_domain_that_does_not_reach_kaeso_yet_is_told_apart(verified, error, no_dns, why, check, on_a_domain):
    caddy(on_a_domain, verified, verified, error)
    if no_dns:
        (on_a_domain.state / "no-dns").touch()
    ran = on_a_domain.run()
    assert ran.returncode == 0, "Kaeso itself is up: " + ran.stdout + ran.stderr
    assert f"https://kaeso.example.com doesn't reach Kaeso yet: {why}" in ran.stderr
    assert check in ran.stderr
    says = "Caddy said 3 min ago" if error == OFFLINE else "The certificate authority answered 3 min ago"
    assert (f"{says}: {error.replace('"', "'")}\n" in ran.stderr) is bool(error)
    assert "Kaeso is running on this machine, but https://kaeso.example.com doesn't reach it yet" in ran.stdout
    assert "running at https" not in ran.stdout


@pytest.mark.parametrize("domain", ["kaeso.example.com", "kaeso.internal"])
def test_the_domain_itself_as_the_address_is_asked_like_any(domain, on_a_domain):
    env = on_a_domain.work / ".env"
    env.write_text(env.read_text().replace("kaeso.example.com", domain) + f"KAESO_PUBLIC_URL=https://{domain}\n")
    code = 35 if domain == "kaeso.example.com" else 7
    caddy(on_a_domain, code, code)
    ran = on_a_domain.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    why = "Caddy has no certificate for it" if code == 35 else "port 443 doesn't answer on this machine"
    assert f"https://{domain} doesn't reach Kaeso yet: {why}" in ran.stderr
    assert f"running at https://{domain}" not in ran.stdout


def test_a_domain_only_this_machine_cannot_resolve_is_a_hint(on_a_domain):
    caddy(on_a_domain, 0, 0)
    (on_a_domain.state / "no-dns").touch()
    ran = on_a_domain.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "This machine finds no DNS record for kaeso.example.com." in ran.stderr
    assert "Kaeso is running at https://kaeso.example.com" in ran.stdout, "with DNS of your own, browsers may well reach it"


@pytest.fixture
def with_an_api_address(on_a_domain, tmp_path) -> WithUpdater:
    """The domain works; the file `api` holds how curl ends for llm.example.com, and `no-api-dns` says it doesn't resolve."""
    caddy(on_a_domain, 0, 0)
    state = on_a_domain.state
    env = on_a_domain.work / ".env"
    env.write_text(env.read_text() + "KAESO_API_URL=https://llm.example.com\n")
    (state / "api").write_text("22")
    stub(tmp_path, "getent", f'[ "$2" != llm.example.com ] || [ ! -f "{state}/no-api-dns" ]')
    stub(tmp_path, "curl", f'''echo "$*" >>"{state}/asked"
case "$*" in *"[::1]"*) exit 7 ;; *llm.example.com*) exit "$(cat "{state}/api")" ;; *) exit 0 ;; esac''')
    return on_a_domain


def test_the_model_apis_own_address_is_asked_too(with_an_api_address):
    ran = with_an_api_address.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "llm.example.com" not in ran.stdout + ran.stderr, "nothing to say about an address that works"
    assert "--resolve llm.example.com:443:127.0.0.1 https://llm.example.com:443/" in (with_an_api_address.state / "asked").read_text()


@pytest.mark.parametrize(
    ("code", "no_dns", "said"),
    [
        (22, True, "This machine finds no DNS record for llm.example.com, where apps reach the model API."),
        (35, False, "https://llm.example.com doesn't answer yet: Caddy has no certificate for it."),
        (60, False, "This machine doesn't trust the certificate Caddy has for llm.example.com"),
    ],
    ids=["dns", "certificate", "authority"],
)
def test_a_model_api_address_that_does_not_work_yet_is_a_hint(code, no_dns, said, with_an_api_address):
    (with_an_api_address.state / "api").write_text(str(code))
    if no_dns:
        (with_an_api_address.state / "no-api-dns").touch()
    ran = with_an_api_address.run()
    assert ran.returncode == 0, "the install itself is up: " + ran.stdout + ran.stderr
    assert said in ran.stderr
    assert "Kaeso is running at https://kaeso.example.com" in ran.stdout


def test_a_certificate_only_this_machine_doubts_is_no_failure_of_the_domain(on_a_domain):
    caddy(on_a_domain, 60, 0)
    ran = on_a_domain.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "This machine doesn't trust the certificate Caddy has for kaeso.example.com." in ran.stderr
    assert "Kaeso is running at https://kaeso.example.com" in ran.stdout


def test_an_address_of_your_own_before_the_domain_is_not_judged_by_caddys_certificate(on_a_domain):
    env = on_a_domain.work / ".env"
    env.write_text(env.read_text() + "KAESO_PUBLIC_URL=https://ai.example.com\n")
    caddy(on_a_domain, 35, 35)
    ran = on_a_domain.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    assert "Kaeso is running at https://ai.example.com" in ran.stdout
    assert "certificate" not in ran.stderr
    (on_a_domain.state / "gateway-down").touch()
    assert on_a_domain.run().returncode == 1


@pytest.mark.parametrize(("own_proxy", "code"), [(True, 0), (False, 1)])
def test_an_install_whose_caddy_publishes_nothing_is_asked_inside(own_proxy, code, on_a_domain):
    (on_a_domain.state / "port").write_text("")
    (on_a_domain.state / "gateway-down").touch()
    if own_proxy:
        (on_a_domain.state / "own-proxy").touch()
    ran = on_a_domain.run()
    assert ran.returncode == code, "a proxy in Caddy's place can't be asked: " + ran.stdout + ran.stderr


def test_the_setup_link_waits_for_the_domain(tmp_path):
    (tmp_path / ".env").write_text("KAESO_DOMAIN=kaeso.example.com\n")
    opened = tmp_path / "opened"
    env = {"DISPLAY": ":0", **stub(tmp_path, "docker", LINK), **stub(tmp_path, "xdg-open", f'echo "$1" >"{opened}"'), **stub(tmp_path, "uname", "echo Linux")}
    code, out, err = run_detached("domain=kaeso.example.com; here=/srv/kaeso; open_browser=yes; unreached=yes; print_setup_link", tmp_path, env, stdout_tty=True)
    assert code == 0, err
    assert "Kaeso is running on this machine, but https://kaeso.example.com doesn't reach it yet. Once it does, open this link to create the first user:" in out
    assert "https://kaeso.example.com/setup#token=stp_1" in out
    assert not opened.exists()


def test_an_updater_that_was_turned_off_in_env_runs_on_after_the_installer(with_updater):
    (with_updater.state / "no-profile").touch()
    ran = with_updater.run()
    assert ran.returncode == 0, ran.stdout + ran.stderr
    stood_still(with_updater, OTHERS_UP)
    assert with_updater.updater() == "running"


def test_the_master_key_comes_from_a_container_that_logs_nothing_into_a_file_only_you_read(tmp_path):
    (tmp_path / "bin").mkdir()
    env = stub(tmp_path, "uname", "echo Linux")
    fake = (
        f'docker() {{ echo "$*" >>"{tmp_path}/calls"; case "$*" in\n'
        f'    "run --rm --log-driver none {gateway_image("40.7.0")} master-key generate") '
        f'stat -c %a master-keys.part >"{tmp_path}/mode"; echo "k0123456789:{"A" * 43}=" ;;\n'
        "  esac; }"
    )
    result = run_part(f'{fake}\nhere="{tmp_path}"; create_master_key "{gateway_image("40.7.0")}" console:test', tmp_path, env)
    assert result.returncode == 0, result.stderr
    calls = (tmp_path / "calls").read_text().splitlines()
    assert calls[0] == f"run --rm --log-driver none {gateway_image('40.7.0')} master-key generate", "Docker's logging driver never sees the key"
    assert (tmp_path / "mode").read_text().strip() == "600", "only you can read the key while it is written"
    assert (tmp_path / "master-keys").read_text() == f"k0123456789:{'A' * 43}=\n"
    assert not (tmp_path / "master-keys.part").exists()
    assert calls[-1].startswith("run --rm --user 0:0 -v") and "chown 65532:" in calls[-1]


@pytest.mark.parametrize("left_out", [False, True], ids=["printed", "left out"])
def test_no_setup_link_keeps_the_link_out_of_the_installers_output(left_out, tmp_path):
    install = an_install(tmp_path, "40.6.0")
    (install / "compose.yaml").write_text(compose_with_console("40.6.0"))
    (install / ".env").write_text("KAESO_DOMAIN=:80\nKAESO_PUBLIC_URL=http://localhost\nEDGE_SUBNET=172.31.83.0/24\nKAESO_UPDATER_TOKEN=kept\nCOMPOSE_PROFILES=updater\n")
    (install / "master-keys").write_text("kept\n")
    release_dir(tmp_path, "40.7.0", compose_with_console("40.7.0"), latest=True)
    state = tmp_path / "state"
    state.mkdir()
    (state / "pulled").write_text("".join(f"{line.split('image: ')[1]}\n" for line in compose_with_console("40.6.0").splitlines() if "image: " in line))
    (state / "started").write_text(gateway_image("40.6.0") + "\n")
    env = {**docker_for_updates(tmp_path, state), "KAESO_RELEASES_URL": (tmp_path / "releases").as_uri(), "COMPOSE_PROJECT_NAME": "kaeso"}
    if left_out:
        env["KAESO_NO_SETUP_LINK"] = "yes"
    with SCRIPT.open() as script:
        result = subprocess.run(
            ["sh", "-s", "--", "--dir", str(install), "--no-open", "--update"],
            stdin=script, env={**os.environ, **env}, capture_output=True, text=True, timeout=60, start_new_session=True,
        )
    assert result.returncode == 0, result.stdout + result.stderr
    calls = (state / "calls").read_text()
    if left_out:
        assert "setup-link" not in calls, "the gateway never printed a link the boot log could keep"
        assert f"Kaeso is running at http://localhost. If it has no users yet, print the one-time setup link in {install.resolve()} with: docker compose exec gateway kaeso-instance setup-link" in result.stdout
    else:
        assert "compose exec -T gateway kaeso-instance setup-link" in calls


@pytest.mark.parametrize(("status", "binary"), [(0, "kaeso-instance"), (126, "kaeso"), (127, "kaeso"), (1, "kaeso-instance")], ids=["new", "old-126", "old-127", "down"])
def test_the_setup_command_the_installer_names_is_the_one_the_image_has(status, binary, tmp_path):
    (tmp_path / ".env").write_text("KAESO_PUBLIC_URL=https://kaeso.example.com\n")
    fake = f'docker() {{ echo "$*" >>"{tmp_path}/calls"; return {status}; }}'
    result = run_part(f'{fake}\nhere="{tmp_path}"; say_setup_command', tmp_path)
    assert result.returncode == 0, result.stderr
    assert (tmp_path / "calls").read_text() == "compose exec -T gateway kaeso-instance --version\n", "asks for the version, never for a link"
    assert result.stdout.strip().endswith(f"docker compose exec gateway {binary} setup-link")


def test_no_setup_link_is_an_option_and_a_variable(tmp_path):
    with SCRIPT.open() as script:
        result = subprocess.run(["sh", "-s", "--", "--help"], stdin=script, capture_output=True, text=True)
    assert "--no-setup-link" in result.stdout and "KAESO_NO_SETUP_LINK=yes" in result.stdout


SECRET_COMMANDS = re.compile(r"\b(master-key generate|setup-link|sign-in-link)\b")


def shipped_commands():
    """Every logical line (backslash continuations joined) of the docs, deploy files and READMEs people copy from."""
    listed = subprocess.run(["git", "ls-files", "apps/docs/content", "deploy", "README.md", "plugins"], cwd=ROOT, capture_output=True, text=True, check=True)
    for name in listed.stdout.split():
        path = ROOT / name
        if path.suffix in (".png", ".svg", ".jpg", ".ico") or not path.is_file():
            continue
        joined = path.read_text(errors="ignore").replace("\\\n", " ")
        for number, line in enumerate(joined.splitlines(), 1):
            yield name, number, line


def test_no_shipped_command_prints_a_secret_from_a_container_whose_output_docker_logs():
    logged = []
    for name, number, line in shipped_commands():
        if not SECRET_COMMANDS.search(line):
            continue
        one_off = re.search(r"\bdocker (container )?run\b", line)
        if "compose run" in line or (one_off and "--log-driver none" not in line):
            logged.append(f"{name}:{number}: {line.strip()[:160]}")
    assert logged == [], "run these with docker compose exec, or docker run --rm --log-driver none:\n" + "\n".join(logged)


def test_no_page_prints_the_master_key_through_a_cloud_run_command():
    retained = re.compile(r"setupLink|SetupLink|setup_link|run-command|RunShellScript|Cloud Shell")
    found = [f"{name}:{number}" for name, number, line in shipped_commands() if "master-keys" in line and retained.search(line)]
    assert found == [], "a cloud keeps a run command's output; read the key over SSH instead: " + ", ".join(found)


@contextmanager
def serving(answer, tls: Path | None = None):
    """A server on this machine that answers every GET with answer(path) -> (status, headers, body); it counts requests."""
    hits: list[str] = []

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            hits.append(self.path)
            status, headers, body = answer(self.path)
            self.send_response(status)
            for name, value in {**headers, "Content-Length": str(len(body))}.items():
                self.send_header(name, value)
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *_):
            pass

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    if tls:
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.minimum_version = ssl.TLSVersion.TLSv1_2
        context.load_cert_chain(tls / "cert.pem", tls / "key.pem")
        server.socket = context.wrap_socket(server.socket, server_side=True)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        yield server.server_address[1], hits
    finally:
        server.shutdown()
        server.server_close()


INSTALLERS = {"instance": SCRIPT, "kaeso command": ROOT / "crates" / "kaeso-cli" / "packaging" / "install.sh"}


def downloader_only(tmp_path: Path, tool: str) -> dict[str, str]:
    """A PATH with one downloader, so the installer takes the branch for it."""
    bin_dir = tmp_path / f"only-{tool}"
    bin_dir.mkdir()
    for name in ("sh", "grep", "rm", tool):
        (bin_dir / name).symlink_to(shutil.which(name))
    return {"PATH": str(bin_dir)}


@pytest.mark.parametrize("tool", ["curl", "wget"])
@pytest.mark.parametrize("installer", INSTALLERS)
def test_a_download_that_starts_on_https_never_follows_a_redirect_to_plain_http(installer, tool, tmp_path):
    if not (shutil.which("openssl") and shutil.which(tool)):
        pytest.skip(f"needs openssl and {tool}")
    functions = INSTALLERS[installer].read_text().rsplit("main \"$@\"", 1)[0]

    def download(url: str, to: Path, env: dict[str, str]) -> subprocess.CompletedProcess:
        return subprocess.run(["sh", "-c", f'{functions}\ndownload "{url}" "{to}"'], cwd=tmp_path, env=env, capture_output=True, text=True)

    subprocess.run(
        ["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1", "-subj", "/CN=localhost",
         "-addext", "subjectAltName=DNS:localhost", "-keyout", tmp_path / "key.pem", "-out", tmp_path / "cert.pem"],
        check=True, capture_output=True,
    )
    (tmp_path / "wgetrc").write_text(f"ca_certificate = {tmp_path / 'cert.pem'}\n")
    env = {"HOME": str(tmp_path), "CURL_CA_BUNDLE": str(tmp_path / "cert.pem"), "WGETRC": str(tmp_path / "wgetrc"), **downloader_only(tmp_path, tool)}
    compose = (200, {}, b"services: {}\n")
    with serving(lambda _: compose) as (plain, plain_hits):
        def answer(path: str):
            to = f"http://127.0.0.1:{plain}/compose.yaml" if path == "/to-http" else f"https://localhost:{tls_port}/final"
            return compose if path == "/final" else (302, {"Location": to}, b"")

        with serving(answer, tls=tmp_path) as (tls_port, _):
            followed = download(f"https://localhost:{tls_port}/to-https", tmp_path / "kept", env)
            assert followed.returncode == 0, followed.stderr
            assert (tmp_path / "kept").read_text() == "services: {}\n", "a redirect that stays on https is followed"

            refused = download(f"https://localhost:{tls_port}/to-http", tmp_path / "downgraded", env)
            assert refused.returncode != 0
            assert not (tmp_path / "downgraded").exists(), "nothing that came over plain http is kept"
            if tool == "curl":
                assert plain_hits == [], "curl never reaches plain http"

    if installer == "instance" and tool == "curl":
        from_folder = tmp_path / "releases" / "compose.yaml"
        from_folder.parent.mkdir()
        from_folder.write_text("services: {}\n")
        local = download(from_folder.as_uri(), tmp_path / "local", env)
        assert local.returncode == 0 and (tmp_path / "local").read_text() == "services: {}\n", "a folder of releases still works"
