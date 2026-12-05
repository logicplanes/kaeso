import asyncio

import httpx2
import pytest
from mcp import Client
from mcp.client.streamable_http import streamable_http_client
from mcp.shared.exceptions import MCPError

from conftest import Install, wait_until

MODERN = "2026-07-28"
VERSIONS = [("auto", MODERN), ("legacy", "2025-11-25")]


class Portal:
    def __init__(self, install: Install, mode: str, key: str | None = None) -> None:
        self.statuses: list[int] = []

        async def seen(response: httpx2.Response) -> None:
            self.statuses.append(response.status_code)

        http = httpx2.AsyncClient(
            headers={"Authorization": f"Bearer {key or install.key}"},
            event_hooks={"response": [seen]},
        )
        self.client = Client(streamable_http_client(install.portal, http_client=http), mode=mode)

    def run(self, steps):
        async def session():
            async with self.client as c:
                try:
                    return await steps(c)
                except MCPError as e:
                    return e

        return asyncio.run(session())


async def names(c: Client) -> tuple[str, list[str]]:
    tools = await c.list_tools()
    return c.protocol_version, [t.name for t in tools.tools]


def call(name: str, arguments: dict):
    async def steps(c: Client):
        await c.list_tools()
        return await c.call_tool(name, arguments)

    return steps


@pytest.mark.parametrize(("mode", "version"), VERSIONS)
def test_the_sdk_lists_the_tools_the_project_turned_on(install: Install, mode: str, version: str) -> None:
    assert Portal(install, mode).run(names) == (version, ["x__create_post", "x__search_posts"])


@pytest.mark.parametrize(("mode", "version"), VERSIONS)
def test_the_sdk_calls_a_tool_and_the_call_is_logged(install: Install, mode: str, version: str) -> None:
    text = f"Hello from {version}"
    result = Portal(install, mode).run(call("x__create_post", {"text": text}))
    assert result.is_error is False
    assert result.content[0].text == f'create_post ran with {{"text":"{text}"}}'

    def logged() -> bool:
        return any(
            c["tool"] == "x__create_post" and c["status"] == "ok" and c["protocol_version"] == version
            for c in install.calls()
        )

    wait_until(logged, "the call reaching the request logs", seconds=30)


@pytest.mark.parametrize("mode", ["auto", "legacy"])
def test_a_tool_the_project_left_off_is_refused(install: Install, mode: str) -> None:
    refused = Portal(install, mode).run(call("x__get_me", {}))
    assert isinstance(refused, MCPError)
    assert (refused.code, refused.error.message) == (
        -32602,
        "The tool `x__get_me` is off in this project; a project admin turns it on under Tools.",
    )


def test_a_key_without_tool_access_is_turned_away(install: Install) -> None:
    portal = Portal(install, "auto", install.plain_key)
    with pytest.raises(Exception):
        portal.run(names)
    assert set(portal.statuses) == {403}


@pytest.mark.parametrize(("mode", "version"), VERSIONS)
def test_the_sdk_reads_a_servers_view_through_the_portal(install: Install, mode: str, version: str) -> None:
    ids = {t["name"]: t["id"] for t in install.tools()}

    def switch(on: bool) -> None:
        r = install.http.patch(f"{install.base}/tools", json={"tools": [{"id": ids["get_me"], "enabled": on}]})
        assert r.status_code == 200, r.text

    async def steps(c: Client):
        tools = await c.list_tools()
        resources = await c.list_resources()
        read = await c.read_resource("ui://x/x/me")
        return tools, resources, read

    switch(True)
    try:
        tools, resources, read = Portal(install, mode).run(steps)
    finally:
        switch(False)
    me = next(t for t in tools.tools if t.name == "x__get_me")
    assert me.meta == {"ui": {"resourceUri": "ui://x/x/me"}}
    assert [(r.uri, r.mime_type) for r in resources.resources] == [
        ("ui://x/x/me", "text/html;profile=mcp-app"),
        ("file://x//notes/today.md", "text/markdown"),
    ]
    item = read.contents[0]
    assert (item.uri, item.mime_type) == ("ui://x/x/me", "text/html;profile=mcp-app")
    assert "Signed in to X" in item.text
    assert item.meta["ui"]["csp"] == {"connectDomains": ["https://api.x.example"]}


@pytest.fixture(scope="module")
def prompt(install: Install) -> str:
    created = install.post(
        f"{install.base}/prompts",
        {
            "name": "support-reply",
            "description": "Answers a customer",
            "version": {
                "messages": [
                    {"role": "system", "content": "You answer for {{company}} in a {{tone}} tone."},
                    {"role": "user", "content": "Customer: {{question}}"},
                ],
                "variables": [{"name": "tone", "default": "friendly"}],
            },
        },
    )
    labelled = install.http.put(f"{install.base}/prompts/{created['name']}/labels/production", json={"version": 1})
    assert labelled.status_code == 200, labelled.text
    return created["name"]


@pytest.mark.parametrize(("mode", "version"), VERSIONS)
def test_the_sdk_lists_the_projects_prompts_and_fills_one_in(install: Install, prompt: str, mode: str, version: str) -> None:
    async def steps(c: Client):
        listed = await c.list_prompts()
        got = await c.get_prompt(prompt, {"company": "Acme", "question": "Where is my parcel?"})
        return c.protocol_version, listed, got

    seen, listed, got = Portal(install, mode).run(steps)
    assert seen == version
    only, server = listed.prompts
    assert server.name == "x__draft_post"
    assert (only.name, only.description) == (prompt, "Answers a customer")
    assert [(a.name, a.required) for a in only.arguments] == [("company", True), ("tone", False), ("question", True)]
    assert [(m.role, m.content.text) for m in got.messages] == [
        ("user", "You answer for Acme in a friendly tone."),
        ("user", "Customer: Where is my parcel?"),
    ]


def test_a_missing_argument_is_named(install: Install, prompt: str) -> None:
    async def steps(c: Client):
        return await c.get_prompt(prompt, {"question": "?"})

    refused = Portal(install, "auto").run(steps)
    assert isinstance(refused, MCPError)
    assert (refused.code, refused.error.message) == (-32602, f"The prompt `{prompt}` needs the argument `company`.")


@pytest.mark.parametrize(("mode", "version"), VERSIONS)
def test_the_sdk_gets_a_servers_prompts_and_resources_through_the_portal(install: Install, mode: str, version: str) -> None:
    async def steps(c: Client):
        listed = await c.list_prompts()
        got = await c.get_prompt("x__draft_post", {"topic": "rust"})
        resources = await c.list_resources()
        templates = await c.list_resource_templates()
        note = await c.read_resource("file://x//notes/today.md")
        topic = await c.read_resource("notes://x/topics/rust")
        return c.protocol_version, listed, got, resources, templates, note, topic

    seen, listed, got, resources, templates, note, topic = Portal(install, mode).run(steps)
    assert seen == version
    drafted = next(p for p in listed.prompts if p.name == "x__draft_post")
    assert (drafted.title, [(a.name, a.required) for a in drafted.arguments]) == ("Draft a post", [("topic", True)])
    assert [(m.role, m.content.text) for m in got.messages] == [("user", "Write a post about rust.")]
    assert ("file://x//notes/today.md", "text/markdown") in [(str(r.uri), r.mime_type) for r in resources.resources]
    assert [t.uri_template for t in templates.resource_templates] == ["notes://x/topics/{topic}"]
    assert [(str(i.uri), i.text) for i in note.contents] == [("file://x//notes/today.md", "Posted twice today.")]
    assert [(str(i.uri), i.text) for i in topic.contents] == [("notes://x/topics/rust", "Notes on rust.")]
