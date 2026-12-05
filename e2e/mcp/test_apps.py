import asyncio
import base64
import hashlib
import json
import secrets
import time
from urllib.parse import parse_qs, urlparse

import httpx
import httpx2
import pytest
from mcp import Client, types
from mcp.client.streamable_http import streamable_http_client

from conftest import Install

REDIRECT = "http://127.0.0.1:50000/callback"
VIEW = "ui://kaeso/stats"


def agent_token(install: Install, project_rights: tuple[str, ...] = ("project.view", "usage.view", "costs.view")) -> str:
    http = httpx.Client(base_url=install.url, timeout=30)
    registered = http.post(
        "/oauth/register",
        json={"client_name": "Claude", "redirect_uris": [REDIRECT], "token_endpoint_auth_method": "none"},
    )
    assert registered.status_code == 201, registered.text
    client = registered.json()["client_id"]
    verifier = secrets.token_urlsafe(48)
    challenge = base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest()).rstrip(b"=").decode()
    asked = http.get(
        "/oauth/authorize",
        params={
            "response_type": "code",
            "client_id": client,
            "redirect_uri": REDIRECT,
            "state": "e2e",
            "code_challenge": challenge,
            "code_challenge_method": "S256",
            "resource": f"{install.url}/mcp",
            "scope": "kaeso",
        },
    )
    assert asked.status_code == 303, asked.text
    request = asked.headers["location"].split("#request=", 1)[1]
    grant = {
        "preset": "builder",
        "customized": False,
        "instance": [],
        "account": ["account.view"],
        "orgs": [
            {
                "org": install.org,
                "included": True,
                "rights": ["org.view", "usage.org.view", "costs.org.view"],
                "projects": {"all": True, "rights": list(project_rights), "selected": []},
            }
        ],
        "future_orgs": None,
    }
    approved = install.post("/platform/v1/me/agent-requests/approve", {"request": request, "name": "Usage view", "grant": grant})
    code = parse_qs(urlparse(approved["redirect_to"]).query)["code"][0]
    tokens = http.post(
        "/oauth/token",
        data={"grant_type": "authorization_code", "code": code, "client_id": client, "redirect_uri": REDIRECT, "code_verifier": verifier},
    )
    assert tokens.status_code == 200, tokens.text
    return tokens.json()["access_token"]


MODES = [("auto", "2026-07-28"), ("legacy", "2025-11-25")]


def run(install: Install, mode: str, version: str, steps, token: str | None = None):
    statuses: list[int] = []

    async def seen(response: httpx2.Response) -> None:
        statuses.append(response.status_code)

    http = httpx2.AsyncClient(headers={"Authorization": f"Bearer {token or agent_token(install)}"}, event_hooks={"response": [seen]})

    async def session():
        async with Client(streamable_http_client(f"{install.url}/mcp", http_client=http), mode=mode) as c:
            out = await steps(c)
            assert c.protocol_version == version
            return out

    out = asyncio.run(session())
    assert statuses and all(s < 400 for s in statuses), statuses
    return out


@pytest.mark.parametrize(("mode", "version"), MODES)
def test_the_sdk_finds_the_usage_view_through_the_tool_and_reads_it(install: Install, mode: str, version: str) -> None:
    async def steps(c: Client):
        tools = await c.list_tools()
        resources = await c.list_resources()
        read = await c.read_resource(VIEW)
        return tools, resources, read

    tools, resources, read = run(install, mode, version, steps)
    stats = next(t for t in tools.tools if t.name == "show_usage_stats")
    assert stats.meta == {"ui": {"resourceUri": VIEW}, "ui/resourceUri": VIEW}
    assert [(r.uri, r.mime_type) for r in resources.resources] == [(VIEW, "text/html;profile=mcp-app")]
    item = read.contents[0]
    assert item.mime_type == "text/html;profile=mcp-app"
    assert item.text.startswith("<!doctype html>")
    assert item.meta["ui"]["csp"] == {"connectDomains": [], "resourceDomains": [], "frameDomains": [], "baseUriDomains": []}


@pytest.mark.parametrize(("mode", "version"), MODES)
def test_the_usage_tool_answers_with_text_and_the_data_the_view_draws(install: Install, mode: str, version: str) -> None:
    async def steps(c: Client):
        return await c.call_tool("show_usage_stats", {"metric": "requests", "range": "7d", "group_by": "provider", "agent_model": "claude"})

    result = run(install, mode, version, steps)
    assert result.is_error is False
    assert result.content[0].text.startswith("Requests of E2E in the last 7 days: 0.")
    data = result.structured_content
    assert (data["metric"], data["range"], data["group_by"], data["step"]) == ("requests", "7d", "provider", "day")
    assert len(data["series"]) == 7
    assert data["scope"]["org"] == {"id": install.org, "name": "E2E"}


@pytest.mark.parametrize(("mode", "version"), MODES)
def test_the_running_requests_answer_at_once_with_what_runs_now(install: Install, mode: str, version: str) -> None:
    token = agent_token(install, ("project.view", "logs.metadata.view"))

    async def steps(c: Client):
        return await c.call_tool(
            "get_project_logs_running",
            {"org": install.org, "project": install.project, "agent_model": "claude"},
            read_timeout_seconds=15,
        )

    started = time.monotonic()
    result = run(install, mode, version, steps, token)
    assert time.monotonic() - started < 15, "the stream lasts two minutes; the tool answers with its first event"
    assert result.is_error is False
    assert result.structured_content == {"kind": "snapshot", "running": [], "progress": [], "ended": [], "total": 0}
    assert json.loads(result.content[0].text) == result.structured_content


@pytest.mark.parametrize(("mode", "version"), MODES)
def test_an_agent_starts_with_the_core_tools_and_turns_on_a_toolset(install: Install, mode: str, version: str) -> None:
    token = agent_token(install, ("project.view", "usage.view", "logs.metadata.view"))
    heard: list[str] = []

    async def note(message) -> None:
        method = getattr(getattr(message, "root", message), "method", None)
        if method:
            heard.append(method)

    async def session():
        http = httpx2.AsyncClient(headers={"Authorization": f"Bearer {token}"})
        async with Client(streamable_http_client(f"{install.url}/mcp", http_client=http), mode=mode, message_handler=note) as c:
            assert c.protocol_version == version
            before = {t.name for t in (await c.list_tools()).tools}
            running = await c.call_tool("search_tools", {"query": "live requests"})
            found = await c.call_tool("search_tools", {"query": "most common failures"})
            described = await c.call_tool("describe_tools", {"names": ["get_project_logs_errors"]})
            called = await c.call_tool(
                "call_tool",
                {"name": "get_project_logs_errors", "arguments": {"org": install.org, "project": install.project, "agent_model": "claude"}},
            )
            if version == "2026-07-28":
                async with c.listen(tools_list_changed=True) as sub:
                    enabled = await c.call_tool("enable_toolsets", {"toolsets": ["logs"]})
                    event = await asyncio.wait_for(sub.__anext__(), 10)
                    heard.append(type(event).__name__)
            else:
                enabled = await c.call_tool("enable_toolsets", {"toolsets": ["logs"]})
            after = {t.name for t in (await c.list_tools()).tools}
            return before, running, found, described, called, enabled, after

    before, running, found, described, called, enabled, after = asyncio.run(session())
    assert {"get_me_memberships", "get_project_logs", "get_project_logs_running", "search_tools", "describe_tools", "enable_toolsets", "call_tool"} <= before
    assert "get_project_logs_errors" not in before
    assert running.structured_content["tools"][0]["name"] == "get_project_logs_running"
    assert running.structured_content["tools"][0]["listed"] is True
    assert found.structured_content["tools"][0]["name"] == "get_project_logs_errors"
    assert found.structured_content["tools"][0]["listed"] is False
    assert described.structured_content["tools"][0]["inputSchema"]["required"] == ["org", "project", "agent_model"]
    assert called.is_error is False
    assert isinstance(called.structured_content["data"], list)
    assert enabled.is_error is False
    assert "get_project_logs_errors" in enabled.structured_content["added"]
    assert "get_project_logs_errors" in after
    assert heard, "the client heard that the list changed"


@pytest.mark.parametrize("answer", ["accept", "decline"])
def test_a_destructive_tool_runs_only_once_the_user_allows_it(install: Install, answer: str) -> None:
    token = agent_token(install, ("project.view", "keys.all.view", "keys.all.manage"))
    key = install.post(f"{install.base}/keys", {"name": f"to disable ({answer})"})["id"]
    asked: list[str] = []

    async def elicit(context, params) -> types.ElicitResult:
        asked.append(params.message)
        return types.ElicitResult(action=answer)

    async def session():
        http = httpx2.AsyncClient(headers={"Authorization": f"Bearer {token}"})
        async with Client(streamable_http_client(f"{install.url}/mcp", http_client=http), mode="auto", elicitation_callback=elicit) as c:
            assert c.protocol_version == "2026-07-28"
            read = await c.call_tool(
                "call_tool",
                {"name": "get_project_key", "arguments": {"org": install.org, "project": install.project, "key": key, "agent_model": "claude"}},
            )
            listed = await c.list_tools()
            keys = await c.call_tool("get_project_keys", {"org": install.org, "project": install.project, "agent_model": "claude"})
            done = await c.call_tool(
                "call_tool",
                {"name": "post_project_key_disable", "arguments": {"org": install.org, "project": install.project, "key": key, "agent_model": "claude"}},
            )
            return read, listed, keys, done, c.server_info

    read, listed, keys, done, server = asyncio.run(session())
    assert server.name == "kaeso"
    assert read.is_error is False
    assert read.structured_content["state"] == "active"
    schema = next(t for t in listed.tools if t.name == "get_project_keys").output_schema
    assert schema["type"] == "object", "the SDK checked the result against it"
    assert keys.is_error is False
    assert len(asked) == 1 and asked[0].startswith("Usage view asks to call post_project_key_disable on "), asked
    state = install.http.get(f"{install.base}/keys/{key}").json()["state"]
    if answer == "accept":
        assert done.is_error is False
        assert state == "disabled"
    else:
        assert done.is_error is True
        assert "didn't allow" in done.content[0].text
        assert state == "active"
