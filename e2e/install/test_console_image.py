import gzip
import json
import re
import shutil
import subprocess
import uuid
from contextlib import contextmanager
from pathlib import Path

import httpx
import pytest
import yaml

from test_install import free_port, poll

ROOT = Path(__file__).resolve().parents[2]
DOCKERFILE = ROOT / "deploy" / "console.Dockerfile"
CONTEXT = [
    "LICENSE",
    "NOTICE.md",
    "packages/ui/LICENSE-Apache-2.0.txt",
    "packages/ui/brand-assets.json",
    "packages/ui/src/styles/fonts/LICENSE-Inter.txt",
    "packages/ui/src/styles/fonts/LICENSE-GeistMono.txt",
    "deploy/console.Dockerfile",
    "deploy/console.Dockerfile.dockerignore",
    "deploy/console/Caddyfile",
    "deploy/console/edge.Caddyfile",
    "deploy/console/serve.sh",
    "deploy/console/edge.sh",
    "deploy/console/caddy-notices.sh",
    "deploy/console/caddy/go.mod",
    "deploy/console/caddy/go.sum",
    "deploy/console/caddy/main.go",
]
ROBOTS_META = '<!--{{with .RespHeader.Get "X-Robots-Tag"}}--><meta name="robots" content="{{html .}}" /><!--{{end}}-->'
NOINDEX = "noindex, nofollow"
NPM_NOTICES = "Kaeso console: third-party notices\n\nreact 19.3.1: MIT; [1]\n"
SHARE = "/share/" + "A" * 43
DIST = {
    "index.html": f'<!doctype html><head>{ROBOTS_META}</head><div id="root"></div>',
    "share.html": f'<!doctype html><head>{ROBOTS_META}<meta property="og:type" content="website" /></head><div id="root"></div>',
    "favicon.svg": "<svg xmlns='http://www.w3.org/2000/svg'/>",
    "assets/index-a1b2c3d4.js": "export {};",
}

CODE = "export const plans = ['free', 'team', 'enterprise'];\n" * 40
# Not Brotli at all: it shows that the file beside the script is sent as it is, not one packed on the way.
PACKED = {"": CODE.encode(), ".br": b"the script, packed with Brotli", ".gz": gzip.compress(CODE.encode())}
SCRIPT = "assets/plans-a1b2c3d4.js"


def page(robots: str | None, file: str = "index.html") -> str:
    meta = f'<!----><meta name="robots" content="{robots}" /><!---->' if robots else "<!---->"
    return DIST[file].replace(ROBOTS_META, meta)


def closed(path: Path) -> None:
    path.chmod(0o700 if path.is_dir() else 0o600)


def checkout_with_umask_077(base: Path) -> tuple[Path, Path]:
    context, build = base / "context", base / "build"
    for name in CONTEXT:
        (context / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / name, context / name)
    (build / "app").mkdir(parents=True, exist_ok=True)
    (build / "app" / "THIRD-PARTY-NOTICES.txt").write_text(NPM_NOTICES)
    dist = build / "app" / "apps" / "console" / "dist"
    for name, text in DIST.items():
        (dist / name).parent.mkdir(parents=True, exist_ok=True)
        (dist / name).write_text(text)
    for ending, content in PACKED.items():
        (dist / (SCRIPT + ending)).write_bytes(content)
    for tree in (context, build):
        for path in [tree, *tree.rglob("*")]:
            closed(path)
    return context, build


@pytest.fixture(scope="module")
def image(tmp_path_factory):
    context, build = checkout_with_umask_077(tmp_path_factory.mktemp("console"))
    tag = f"kaeso-console:umask-{uuid.uuid4().hex[:8]}"
    built = subprocess.run(
        ["docker", "build", "--progress=plain", "-f", str(context / "deploy" / "console.Dockerfile")]
        + ["--build-context", f"build={build}", "-t", tag, str(context)],
        capture_output=True,
        text=True,
    )
    assert built.returncode == 0, built.stderr[-4000:]
    try:
        yield tag
    finally:
        subprocess.run(["docker", "image", "rm", "-f", tag], check=False, capture_output=True)


def test_an_image_built_from_a_umask_077_checkout_serves_the_console(image):
    port = free_port()
    name = f"kaeso-console-umask-{uuid.uuid4().hex[:8]}"
    subprocess.run(["docker", "run", "-d", "--name", name, "-p", f"127.0.0.1:{port}:3000", image], check=True, capture_output=True)
    try:
        url = f"http://127.0.0.1:{port}"

        def healthy() -> bool:
            try:
                return httpx.get(f"{url}/healthz", timeout=2).text == "ok"
            except httpx.HTTPError:
                return False

        try:
            poll(healthy, "the console answering /healthz", seconds=30)
        except TimeoutError as error:
            logs = subprocess.run(["docker", "logs", name], capture_output=True, text=True)
            files = subprocess.run(["docker", "run", "--rm", "--entrypoint", "ls", image, "-lnR", "/etc/caddy", "/srv"], capture_output=True, text=True)
            raise AssertionError(f"{error}; the container logged: {logs.stdout}{logs.stderr}; its files: {files.stdout}") from error
        for path, text in DIST.items():
            reply = httpx.get(f"{url}/{path}", timeout=5)
            assert reply.status_code == 200, f"/{path}: {reply.status_code}"
            assert reply.text == (page(NOINDEX, path) if path.endswith(".html") else text)
        keys = httpx.get(f"{url}/keys", timeout=5)
        assert keys.text == page(NOINDEX)
        assert "microphone=(self)" in keys.headers["permissions-policy"], "the Playground records audio for transcription"
        assert "camera=()" in keys.headers["permissions-policy"]
        assert "media-src 'self' blob:" in keys.headers["content-security-policy"], "generated audio plays from blob: links"
        files = subprocess.run(
            ["docker", "exec", name, "stat", "-c", "%a %U %n", "/etc/caddy/Caddyfile", "/srv", "/srv/index.html", "/srv/assets"],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.splitlines()
        assert files == ["444 root /etc/caddy/Caddyfile", "755 root /srv", "555 root /srv/index.html", "555 root /srv/assets"]
    finally:
        subprocess.run(["docker", "rm", "-f", name], check=False, capture_output=True)


@contextmanager
def console(image: str, **env: str):
    port = free_port()
    name = f"kaeso-console-robots-{uuid.uuid4().hex[:8]}"
    flags = [arg for key, value in env.items() for arg in ("-e", f"{key}={value}")]
    subprocess.run(["docker", "run", "-d", "--name", name, *flags, "-p", f"127.0.0.1:{port}:3000", image], check=True, capture_output=True)
    try:
        url = f"http://127.0.0.1:{port}"

        def healthy() -> bool:
            try:
                return httpx.get(f"{url}/healthz", timeout=2).text == "ok"
            except httpx.HTTPError:
                return False

        poll(healthy, "the console answering /healthz", seconds=30)
        yield url
    finally:
        subprocess.run(["docker", "rm", "-f", name], check=False, capture_output=True)


def robots_tag(url: str) -> str | None:
    return httpx.get(url, timeout=5).headers.get("x-robots-tag")


def test_by_default_every_answer_of_the_console_asks_crawlers_to_leave_it_out(image):
    with console(image) as url:
        robots = httpx.get(f"{url}/robots.txt", timeout=5)
        assert robots.text == "User-agent: *\nDisallow: /\n"
        assert robots.headers["content-type"] == "text/plain; charset=utf-8"
        for path in ["/", "/sign-in", "/sign-up", "/keys", "/robots.txt", "/healthz", "/favicon.svg", "/assets/index-a1b2c3d4.js", SHARE]:
            assert robots_tag(f"{url}{path}") == NOINDEX, path
        for path in ["/sign-in", "/keys"]:
            assert httpx.get(f"{url}{path}", timeout=5).text == page(NOINDEX), path
        assert httpx.get(f"{url}{SHARE}", timeout=5).text == page(NOINDEX, "share.html")


def test_with_search_engines_on_only_the_sign_in_page_and_what_draws_it_may_be_indexed(image):
    with console(image, KAESO_SEARCH_ENGINES=" yes ") as url:
        robots = httpx.get(f"{url}/robots.txt", timeout=5)
        assert robots.text.splitlines() == [
            "User-agent: *",
            "Allow: /sign-in$",
            "Allow: /assets/",
            "Allow: /favicon",
            "Allow: /apple-touch-icon.png",
            "Disallow: /",
        ]
        reply = httpx.get(f"{url}/sign-in", timeout=5)
        assert "x-robots-tag" not in reply.headers
        assert reply.text == page(None)
        for path in ["/favicon.svg", "/assets/index-a1b2c3d4.js"]:
            assert robots_tag(f"{url}{path}") is None, path
        noindex = ["/", "/sign-in?next=%2Fkeys", "/keys", "/robots.txt", "/healthz", SHARE]
        sign_up_and_missing_files = ["/sign-up", "/favicon-missing.png", "/theme-init.js", "/apple-touch-icon.png", "/assets/missing.js"]
        for path in noindex + sign_up_and_missing_files:
            assert robots_tag(f"{url}{path}") == NOINDEX, path
        assert httpx.get(f"{url}/keys", timeout=5).text == page(NOINDEX)
        assert httpx.get(f"{url}{SHARE}", timeout=5).text == page(NOINDEX, "share.html"), "a shared link is never indexed"


def test_a_missing_file_carries_the_security_headers_and_stays_out_of_caches(image):
    names = ["content-security-policy", "x-content-type-options", "x-frame-options", "referrer-policy", "permissions-policy"]
    names += ["cross-origin-opener-policy", "cross-origin-resource-policy"]
    with console(image) as url:
        there = httpx.get(f"{url}/assets/index-a1b2c3d4.js", timeout=5)
        missing = httpx.get(f"{url}/assets/index-00000000.js", timeout=5)
        assert (there.status_code, missing.status_code) == (200, 404)
        assert all(name in there.headers for name in names), there.headers
        assert {name: missing.headers.get(name) for name in names} == {name: there.headers[name] for name in names}
        assert there.headers["cache-control"] == "public, max-age=31536000, immutable"
        assert missing.headers["cache-control"] == "no-store", "it may exist a moment later, while the console is being updated"


def test_a_file_is_sent_packed_ahead_of_time_to_a_browser_that_can_unpack_it(image):
    with console(image) as url:

        def asked(path: str, accepted: str) -> tuple[httpx.Headers, bytes]:
            with httpx.stream("GET", f"{url}/{path}", headers={"Accept-Encoding": accepted}, timeout=5) as reply:
                assert reply.is_success, reply.status_code
                return reply.headers, b"".join(reply.iter_raw())

        tags = set()
        for accepted, encoding, twin in [("gzip, deflate, br, zstd", "br", ".br"), ("gzip, deflate", "gzip", ".gz"), ("identity", None, "")]:
            headers, content = asked(SCRIPT, accepted)
            assert (headers.get("content-encoding"), content) == (encoding, PACKED[twin]), accepted
            assert headers["content-type"].startswith("text/javascript"), accepted
            assert "accept-encoding" in headers["vary"].lower(), accepted
            assert headers["cache-control"] == "public, max-age=31536000, immutable", accepted
            assert headers["content-security-policy"], accepted
            tags.add(headers["etag"])
        assert len(tags) == 3, "a cache in between tells the three apart"
        headers, content = asked("assets/index-a1b2c3d4.js", "br")
        assert (headers.get("content-encoding"), content) == (None, DIST["assets/index-a1b2c3d4.js"].encode()), "without a twin it is sent as it is"
        headers, content = asked("sign-in", "br")
        assert content.decode() == page(NOINDEX), "the page is written for each request"


def test_the_console_stops_with_a_message_when_kaeso_search_engines_isnt_true_or_false(image):
    run = subprocess.run(["docker", "run", "--rm", "-e", "KAESO_SEARCH_ENGINES=sometimes", image], capture_output=True, text=True, timeout=60)
    assert run.returncode == 1
    assert 'kaeso-console: KAESO_SEARCH_ENGINES must be true or false, as for the gateway, not "sometimes"' in run.stderr


def test_robots_txt_allows_exactly_what_the_console_serves_without_noindex():
    caddyfile = (ROOT / "deploy" / "console" / "Caddyfile").read_text()
    on = caddyfile[caddyfile.index("(search-engines-true) {") :]
    on = on[: on.index("\n}\n")]
    expression = re.search(r"@noindex not expression `(.+)`", on).group(1)
    pages_part, files_part = expression.split(" || ")
    pages = re.findall(r"'(/[^']*)'", pages_part)
    files = re.findall(r"'(/[^']*)'", files_part)
    assert pages_part.endswith("&& {query} == '')"), "a query, such as the sign-in page's next, keeps noindex"
    assert files_part.endswith("&& file())"), "a path that names no file falls back to a page, which keeps noindex"
    allowed = [line.strip().removeprefix("Allow: ") for line in on.splitlines() if line.strip().startswith("Allow: ")]
    assert allowed == [f"{p}$" for p in pages] + [f.removesuffix("*") for f in files]
    assert [line.strip() for line in on.splitlines() if line.strip().startswith(("Disallow:", "User-agent:"))] == ["User-agent: *", "Disallow: /"]
    public = {p.name for p in (ROOT / "apps" / "console" / "public").iterdir()}
    vite = (ROOT / "apps" / "console" / "vite.config.ts").read_text()
    for file in files:
        name = file.removeprefix("/")
        if name == "assets/*":
            continue
        shipped = any(p.startswith(name.removesuffix("*")) for p in public) or f'"{name}"' in vite
        assert shipped, f"{file} is a file the console serves"
    assert ROBOTS_META in vite, "the console's build writes the template these tests serve"


def front_door(domain: str, image: str, site: Path, public_url: str = "", api_url: str = "") -> subprocess.CompletedProcess:
    compose = yaml.safe_load((ROOT / "deploy" / "compose.yaml").read_text())
    site.mkdir()
    site.chmod(0o755)
    (site / "Caddyfile").write_text(compose["configs"]["caddyfile"]["content"].replace("$$", "$"))
    (site / "Caddyfile").chmod(0o644)
    script = compose["services"]["caddy-init"]["command"][2].replace("$$", "$")
    script = script.replace("exec chown -R 65532:65532 /data /config", "chmod 644 /site/tls.caddy /site/api.caddy")
    return subprocess.run(
        ["docker", "run", "--rm", "--user", "0:0", "--network", "none", "-e", f"KAESO_DOMAIN={domain}"]
        + ["-e", f"KAESO_PUBLIC_URL={public_url}", "-e", f"KAESO_API_URL={api_url}"]
        + ["-v", f"{site}:/site", "--entrypoint", "sh", image, "-c", script],
        check=not api_url,
        capture_output=True,
        text=True,
    )


@pytest.mark.parametrize("domain", ["localhost", "kaeso.example.com:8443", ":80", "http://kaeso.example.com", "kaeso.example.com:80"])
def test_caddy_takes_the_front_doors_tls_settings_for_every_kind_of_domain(image, tmp_path, domain):
    front_door(domain, image, tmp_path / "site")
    written = (tmp_path / "site" / "tls.caddy").read_text()
    serves_tls = domain in ("localhost", "kaeso.example.com:8443")
    assert ("curves x25519mlkem768 x25519 secp256r1 secp384r1" in written) is serves_tls, written
    checked = subprocess.run(
        ["docker", "run", "--rm", "-e", f"KAESO_DOMAIN={domain}", "-v", f"{tmp_path / 'site'}:/etc/caddy:ro"]
        + ["--entrypoint", "caddy", image, "validate", "--config", "/etc/caddy/Caddyfile", "--adapter", "caddyfile"],
        capture_output=True,
        text=True,
        timeout=120,
    )
    assert checked.returncode == 0, checked.stderr[-2000:]


def adapted(site: Path, image: str, domain: str) -> dict:
    out = subprocess.run(
        ["docker", "run", "--rm", "-e", f"KAESO_DOMAIN={domain}", "-v", f"{site}:/etc/caddy:ro"]
        + ["--entrypoint", "caddy", image, "adapt", "--config", "/etc/caddy/Caddyfile", "--adapter", "caddyfile"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    return json.loads(out)


def sites(caddy: dict) -> dict[str, str]:
    """Each hostname Caddy has a site for, with the port that serves it."""
    servers = caddy["apps"]["http"]["servers"].values()
    routes = [(host, s["listen"][0], r) for s in servers for r in s["routes"] for m in r.get("match", [{}]) for host in m.get("host", ["any"])]
    return {host: listen for host, listen, _ in routes if "127.0.0.1" not in listen}


@pytest.mark.parametrize(
    ("domain", "public_url", "api_url", "added"),
    [
        ("kaeso.example.com", "", "https://LLM.example.com/", {"llm.example.com": ":443"}),
        (":80", "https://kaeso.example.com", "https://llm.example.com", {"llm.example.com": ":80", "llm.example.com.": ":80"}),
        ("localhost", "https://localhost:8443", "https://api.localhost:8443", {"api.localhost": ":443"}),
        ("kaeso.example.com", "", "https://Kaeso.example.com", {}),
        (":80", "https://kaeso.example.com", "https://kaeso.example.com", {}),
        ("kaeso.example.com", "", "", {}),
    ],
)
def test_the_model_apis_own_hostname_is_a_site_beside_the_domains(image, tmp_path, domain, public_url, api_url, added):
    made = front_door(domain, image, tmp_path / "site", public_url, api_url)
    assert made.returncode == 0, made.stderr
    served = sites(adapted(tmp_path / "site", image, domain))
    own = "any" if domain == ":80" else domain
    assert served == {own: ":80" if domain == ":80" else ":443", **added}


@pytest.mark.parametrize(
    ("domain", "api_url", "said"),
    [
        ("kaeso.example.com, llm.example.com", "https://llm.example.com", "Take llm.example.com out of KAESO_DOMAIN"),
        ("kaeso.example.com", "https://llm.example.com/v1", "KAESO_API_URL must be an address such as https://llm.example.com"),
    ],
)
def test_the_front_door_never_shares_the_model_apis_hostname_with_the_console(image, tmp_path, domain, api_url, said):
    made = front_door(domain, image, tmp_path / "site", "https://kaeso.example.com", api_url)
    assert made.returncode == 1
    assert said in made.stderr
    assert (tmp_path / "site" / "api.caddy").read_text() == ""


@pytest.mark.parametrize(
    ("public_url", "api_url", "added"),
    [
        ("https://kaeso.example.com", "https://LLM.example.com/", {"llm.example.com", "llm.example.com."}),
        ("https://kaeso.example.com", "https://Kaeso.example.com", set()),
        ("", "", set()),
    ],
)
def test_the_platform_edge_gives_the_model_apis_own_hostname_a_site_without_the_console(image, public_url, api_url, added):
    script = (ROOT / "deploy" / "console" / "edge.sh").read_text().replace("exec caddy run", "exec caddy adapt")
    out = subprocess.run(
        ["docker", "run", "--rm", "-e", "KAESO_GATEWAY_UPSTREAM=gateway:8080", "-e", "KAESO_CONSOLE_UPSTREAM=console:3000"]
        + ["-e", f"KAESO_PUBLIC_URL={public_url}", "-e", f"KAESO_API_URL={api_url}", "--entrypoint", "sh", image, "-c", script],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    [server] = json.loads(out)["apps"]["http"]["servers"].values()
    own = {host: json.dumps(r) for r in server["routes"] for m in r.get("match", []) for host in m.get("host", [])}
    assert own.keys() == added
    assert all("gateway:8080" in route and "console:3000" not in route for route in own.values())


def test_the_front_door_settles_on_a_post_quantum_key_exchange_and_still_takes_classical_clients(image, tmp_path):
    front_door("localhost", image, tmp_path / "site")
    name = f"kaeso-front-door-{uuid.uuid4().hex[:8]}"
    subprocess.run(
        ["docker", "run", "-d", "--name", name, "--sysctl", "net.ipv4.ip_unprivileged_port_start=0", "-e", "KAESO_DOMAIN=localhost"]
        + ["-v", f"{tmp_path / 'site'}:/etc/caddy:ro", image, "caddy", "run", "--config", "/etc/caddy/Caddyfile", "--adapter", "caddyfile"],
        check=True,
        capture_output=True,
    )
    alpine = re.search(r"^FROM (alpine:\S+)$", DOCKERFILE.read_text(), re.M).group(1)
    shake = "; ".join(
        f"echo '== {groups}'; echo | openssl s_client -connect 127.0.0.1:443 -servername localhost -groups {groups} 2>&1"
        for groups in ("X25519MLKEM768:X25519", "secp384r1", "X25519")
    )
    try:
        def handshakes() -> str | None:
            run = subprocess.run(
                ["docker", "run", "--rm", "--network", f"container:{name}", alpine, "sh", "-c", f"apk add -q --no-cache openssl >/dev/null && {shake}"],
                capture_output=True,
                text=True,
                timeout=120,
            )
            return run.stdout if "Negotiated TLS1.3 group" in run.stdout else None

        out = poll(handshakes, "a TLS handshake with the front door", seconds=60)
        hybrid, p384, x25519 = out.split("== ")[1:]
        assert "Negotiated TLS1.3 group: X25519MLKEM768" in hybrid, hybrid
        assert "Peer Temp Key: ECDH, secp384r1, 384 bits" in p384, p384
        assert "Peer Temp Key: X25519, 253 bits" in x25519, x25519
    finally:
        subprocess.run(["docker", "rm", "-f", name], check=False, capture_output=True)


def modules() -> dict[str, str]:
    lines = (ROOT / "deploy" / "console" / "caddy" / "go.mod").read_text().splitlines()
    fields = [line.removeprefix("require ").split() for line in lines]
    return {f[0]: f[1] for f in fields if len(f) >= 2 and f[1].startswith("v")}


def test_caddy_is_built_from_the_committed_module_versions(image):
    info = subprocess.run(
        ["docker", "run", "--rm", "--entrypoint", "caddy", image, "build-info"], check=True, capture_output=True, text=True
    ).stdout.splitlines()
    built = {f[1]: f[2] for f in (line.split("\t") for line in info) if len(f) > 2 and f[0] == "dep"}
    assert "github.com/caddyserver/caddy/v2" in built and "golang.org/x/net" in built
    assert {name: committed for name, committed in modules().items() if name in built} == built


def test_the_image_carries_the_licences_of_the_npm_packages_and_go_modules_it_is_built_from(image):
    def read(path: str) -> str:
        return subprocess.run(["docker", "run", "--rm", "--entrypoint", "cat", image, path], check=True, capture_output=True, text=True).stdout

    assert read("/usr/share/doc/kaeso-console/THIRD-PARTY-NOTICES.txt") == NPM_NOTICES
    caddy = read("/usr/share/doc/kaeso-console/THIRD-PARTY-NOTICES-caddy.txt")
    assert caddy.startswith("Caddy and the Go modules it is built from: third-party notices")
    assert "\n=== github.com/caddyserver/caddy/v2@v" in caddy
    assert f"\n=== golang.org/x/net@{modules()['golang.org/x/net']}\n--- LICENSE\n" in caddy
    assert "Copyright 2009 The Go Authors" in caddy


def test_the_console_stops_with_a_message_when_it_cannot_read_its_files(image):
    run = subprocess.run(
        ["docker", "run", "--rm", "--tmpfs", "/srv:mode=0700", image],
        capture_output=True,
        text=True,
        timeout=60,
    )
    assert run.returncode == 1
    assert "kaeso-console: user console cannot read these files, so the console cannot start" in run.stderr
    assert "/srv" in run.stderr


def test_the_console_image_sets_the_permissions_of_every_file_it_copies():
    lines = DOCKERFILE.read_text().splitlines()
    final = lines[max(i for i, line in enumerate(lines) if line.startswith("FROM ")) :]
    copies = [line for line in final if line.startswith("COPY ")]
    assert copies and all("--chmod=" in line for line in copies), copies
    assert final.index("USER console") < final.index(next(line for line in final if line.startswith("RUN caddy validate")))
    assert final[-1] == 'CMD ["/usr/local/bin/kaeso-console"]'


@pytest.mark.parametrize("target", ["mock", "gateway"])
def test_the_gateway_images_set_the_permissions_of_every_file_they_copy(target):
    lines = (ROOT / "deploy" / "gateway.Dockerfile").read_text().splitlines()
    start = next(i for i, line in enumerate(lines) if line.startswith("FROM ") and line.endswith(f" AS {target}"))
    end = next((i for i, line in enumerate(lines[start + 1 :], start + 1) if line.startswith("FROM ")), len(lines))
    copies = [line for line in lines[start:end] if line.startswith("COPY ")]
    assert copies and all("--chmod=" in line for line in copies), copies
