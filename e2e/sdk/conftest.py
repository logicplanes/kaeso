import os
import re
import socket
import subprocess
import time
from dataclasses import dataclass
from pathlib import Path

import anthropic
import httpx
import openai
import pytest
from elevenlabs import ElevenLabs
from google import genai
from google.genai import types

ROOT = Path(__file__).resolve().parents[2]
BIN = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "debug"
LOGS = ROOT / "target" / "e2e"
OPENAI_SECRET = "sk-test-openai-e2e-credential"
ANTHROPIC_SECRET = "sk-ant-test-e2e-credential"
GOOGLE_SECRET = "AIzaSyTestGoogleE2eCredential00000000"
ELEVENLABS_SECRET = "sk_test-elevenlabs-e2e-credential-0000000"
XAI_SECRET = "xai-test-e2e-credential"
MINIMAX_SECRET = "sk-test-minimax-e2e-credential"
OPENROUTER_SECRET = "sk-or-v1-test-openrouter-e2e-credential"
SETUP_LINK = re.compile(r"#token=(\S+)")


@dataclass
class Gateway:
    url: str
    mock: str
    setup_token: str


def free_port() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def wait_until(check, what: str, seconds: float = 60) -> None:
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if check():
            return
        time.sleep(0.1)
    raise TimeoutError(f"{what} did not happen within {seconds} seconds")


def answers(url: str) -> bool:
    try:
        return httpx.get(url, timeout=1).status_code == 200
    except httpx.HTTPError:
        return False


def stop(process: subprocess.Popen) -> None:
    process.terminate()
    try:
        process.wait(timeout=15)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait()


def first_line(process: subprocess.Popen) -> str:
    line = process.stdout.readline().strip()
    assert line, "a mock server stopped before it said where it listens"
    return line


# The gateway has to know its port before it starts, and until it listens any connection on the
# machine can be given that port: then it starts again on another.
def start_gateway(kaeso: str, env: dict, log_path: Path, ready) -> tuple[subprocess.Popen, str]:
    for _ in range(5):
        port = free_port()
        url = f"http://localhost:{port}"
        env.update(KAESO_PUBLIC_URL=url, KAESO_LISTEN=f"127.0.0.1:{port}")
        with open(log_path, "w") as log:
            server = subprocess.Popen([kaeso, "serve"], env=env, stdout=log, stderr=subprocess.STDOUT)
        try:
            wait_until(lambda: server.poll() is not None or ready(url), f"the gateway being ready (log: {log_path})")
        except TimeoutError:
            stop(server)
            raise
        if server.poll() is None:
            return server, url
        if "Address already in use" not in log_path.read_text():
            break
    raise RuntimeError(f"the gateway stopped before it was ready (log: {log_path})")


@pytest.fixture(scope="session")
def gateway():
    built = os.environ.get("KAESO_TEST_GATEWAY_BINARY")
    packages = ["-p", "kaeso-testkit"] if built else ["-p", "kaeso-instance", "-p", "kaeso-testkit"]
    subprocess.run(["cargo", "build", "--quiet", *packages, "--bins"], cwd=ROOT, check=True)
    LOGS.mkdir(parents=True, exist_ok=True)
    testkit, kaeso = str(BIN / "kaeso-testkit"), built or str(BIN / "kaeso-instance")

    with open(LOGS / "mock.log", "w") as mock_log:
        mock = subprocess.Popen(
            [testkit, "mock-provider"], stdout=subprocess.PIPE, stderr=mock_log, text=True
        )
    mock_url = first_line(mock)
    services = subprocess.run(
        [testkit, "fresh-services", "--temporary"], capture_output=True, text=True, check=True
    ).stdout
    env = dict(os.environ)
    env.update(line.split("=", 1) for line in services.splitlines() if "=" in line)
    database = env["KAESO_CLICKHOUSE_DATABASE"]
    env.update(
        KAESO_METRICS_LISTEN="127.0.0.1:0",
        KAESO_MASTER_KEYS=subprocess.check_output([kaeso, "master-key", "generate"], text=True).strip(),
        KAESO_MAIL_TRANSPORT="log",
        KAESO_KPMR_SYNC="false",
        KAESO_USAGE_REPORT="off",
        KAESO_LOG_FORMAT="json",
        KAESO_PROVIDERS_OPENAI_BASE_URL=mock_url,
        KAESO_PROVIDERS_ANTHROPIC_BASE_URL=mock_url,
        KAESO_PROVIDERS_GOOGLE_BASE_URL=mock_url,
        KAESO_PROVIDERS_ELEVENLABS_BASE_URL=mock_url,
        KAESO_PROVIDERS_XAI_BASE_URL=mock_url,
        KAESO_PROVIDERS_MINIMAX_BASE_URL=mock_url,
        KAESO_PROVIDERS_OPENROUTER_BASE_URL=mock_url,
        KAESO_STREAMS_KEEPALIVE_INTERVAL="1s",
    )
    log_path = LOGS / "gateway.log"
    server = None
    try:
        server, url = start_gateway(kaeso, env, log_path, lambda url: answers(f"{url}/healthz"))
        printed = subprocess.run([kaeso, "setup-link"], env=env, capture_output=True, text=True, check=True).stdout
        token = SETUP_LINK.search(printed).group(1)
        assert token not in log_path.read_text(), "the setup token reached the gateway's log"
        yield Gateway(url=url, mock=mock_url, setup_token=token)
    finally:
        if server:
            stop(server)
        stop(mock)
        subprocess.run([testkit, "drop-services", database], check=False)


# A model KPMR doesn't list, so the day a provider shuts one down never ends these tests.
def custom(takes: str, gives: str, per: str) -> dict:
    prices = [{"per": per, "of": "input", "usd": "0.01"}]
    return {
        "custom": True,
        "overrides": {"input_modalities": [takes], "output_modalities": [gives], "unit_prices": prices},
    }


class Install:
    def __init__(self, gateway: Gateway) -> None:
        self.url = gateway.url
        self.http = httpx.Client(base_url=gateway.url, headers={"origin": gateway.url}, timeout=30)
        self.post(
            "/platform/v1/auth/setup",
            {
                "token": gateway.setup_token,
                "email": "owner@example.com",
                "name": "Owner",
                "password": "correct horse battery",
                "org_name": "E2E",
            },
        )
        session = self.http.get("/platform/v1/auth/session").json()
        self.org = session["memberships"][0]["org_id"]
        self.project = self.post(f"/platform/v1/orgs/{self.org}/projects", {"name": "E2E"})["id"]
        self.base = f"/platform/v1/orgs/{self.org}/projects/{self.project}"
        for provider, secret in (
            ("openai", OPENAI_SECRET),
            ("anthropic", ANTHROPIC_SECRET),
            ("google", GOOGLE_SECRET),
            ("elevenlabs", ELEVENLABS_SECRET),
            ("xai", XAI_SECRET),
            ("minimax", MINIMAX_SECRET),
            ("openrouter", OPENROUTER_SECRET),
        ):
            self.post(
                f"/platform/v1/orgs/{self.org}/credentials",
                {"provider": provider, "name": provider, "secret": secret},
            )
        self.models = {}
        for provider, model, more in (
            ("anthropic", "claude-haiku-4-5", None),
            ("anthropic", "claude-sonnet-4-6", None),
            ("openai", "gpt-5.6-luna", None),
            ("openai", "gpt-5.4-mini", None),
            ("openai", "text-embedding-3-small", None),
            ("openai", "gpt-5.6-sol", {"overrides": {"timeout_seconds": 2}}),
            ("google", "gemini-3.5-flash", None),
            ("google", "gemini-embedding-2", None),
            ("openai", "gpt-image-2.6-flare", None),
            ("google", "gemini-3.1-flash-image", None),
            ("openai", "gpt-e2e-tts", custom("text", "audio", "million_characters")),
            ("openai", "whisper-e2e", custom("audio", "text", "minute")),
            ("openai", "gpt-e2e-transcribe", custom("audio", "text", "minute")),
            ("openai", "gpt-realtime-2.1", None),
            ("elevenlabs", "eleven_flash_v2_5", None),
            ("elevenlabs", "eleven_text_to_sound_v2", None),
            ("elevenlabs", "scribe_v2", None),
            ("elevenlabs", "scribe_v2_realtime", None),
            ("elevenlabs", "gpt-image-1.5", None),
            ("xai", "grok-imagine-video-1.5", None),
            ("minimax", "MiniMax-Hailuo-2.3", None),
            ("openai", "gpt-6-luna", None),
            ("google", "gemini-decision-1", None),
            ("openrouter", "typesafe/jev-1.14", None),
        ):
            body = {"provider": provider, "model_id": model, **(more or {})}
            self.models[model] = self.post(f"{self.base}/models", body)["id"]
        self.post(
            f"{self.base}/aliases",
            {
                "name": "chat-default",
                "route": {"type": "model", "model": self.models["claude-haiku-4-5"]},
            },
        )
        self.key = self.post(f"{self.base}/keys", {"name": "e2e"})["secret"]
        self.narrow_key = self.post(
            f"{self.base}/keys", {"name": "narrow", "models": [self.models["gpt-5.6-luna"]]}
        )["secret"]
        self.platform_key = self.post(f"{self.base}/keys", {"name": "platform", "access": "platform"})[
            "secret"
        ]

    def post(self, path: str, body: dict) -> dict:
        r = self.http.post(path, json=body)
        assert r.status_code in (200, 201), r.text
        return r.json()


@pytest.fixture(scope="session")
def install(gateway: Gateway) -> Install:
    return Install(gateway)


@pytest.fixture
def oa(install: Install) -> openai.OpenAI:
    return openai.OpenAI(base_url=f"{install.url}/v1", api_key=install.key, max_retries=0)


@pytest.fixture
def el(install: Install) -> ElevenLabs:
    return ElevenLabs(base_url=install.url, api_key=install.key)


@pytest.fixture
def an(install: Install) -> anthropic.Anthropic:
    return anthropic.Anthropic(base_url=install.url, api_key=install.key, max_retries=0)


@pytest.fixture(params=[None, "v1beta"], ids=["v1", "v1beta"])
def gemini_version(request) -> str | None:
    return request.param


@pytest.fixture
def gg(install: Install, gemini_version: str | None) -> genai.Client:
    return genai.Client(
        api_key=install.key,
        http_options=types.HttpOptions(
            base_url=install.url, api_version=gemini_version, retry_options=types.HttpRetryOptions(attempts=1)
        ),
    )


class Mock:
    def __init__(self, url: str) -> None:
        self.http = httpx.Client(base_url=url, timeout=10)

    def reset(self) -> None:
        self.http.post("/__mock/reset").raise_for_status()

    def received(self) -> list:
        return self.http.get("/__mock/received").json()

    def last(self) -> dict:
        return self.received()[-1]

    def streams(self) -> dict:
        return self.http.get("/__mock/streams").json()


@pytest.fixture
def mock(gateway: Gateway) -> Mock:
    m = Mock(gateway.mock)
    m.reset()
    return m
