import base64
import time

import anthropic
import pytest

TINY_PNG = base64.b64encode(
    bytes.fromhex(
        "89504e470d0a1a0a0000000d4948445200000001000000010806000000"
        "1f15c4890000000d49444154789c6360000002000154a24f5f0000000049454e44ae426082"
    )
).decode()
TINY_PDF = base64.b64encode(b"%PDF-1.4\n1 0 obj<<>>endobj\ntrailer<<>>\n%%EOF").decode()


def user(text: str) -> list:
    return [{"role": "user", "content": text}]


def test_messages(an, mock):
    r = an.messages.create(model="claude-haiku-4-5", max_tokens=100, messages=user("Hello"))
    assert r.type == "message" and r.content[0].type == "text"
    sent = mock.last()
    assert sent["path"] == "/v1/messages"
    assert sent["headers"]["x-api-key"].startswith("sk-ant-test")


def test_alias_and_prefixed_names(an, mock):
    an.messages.create(model="chat-default", max_tokens=50, messages=user("Hi"))
    assert mock.last()["body"]["model"] == "claude-haiku-4-5"
    an.messages.create(model="anthropic/claude-haiku-4-5", max_tokens=50, messages=user("Hi"))
    assert mock.last()["body"]["model"] == "claude-haiku-4-5"


def test_streaming(an, mock):
    with an.messages.stream(model="claude-haiku-4-5", max_tokens=100, messages=user("Hello")) as s:
        text = "".join(s.text_stream)
        final = s.get_final_message()
    assert text and final.stop_reason == "end_turn"
    assert final.usage.output_tokens > 0


def test_streaming_from_an_openai_model(an, mock):
    with an.messages.stream(model="gpt-5.6-luna", max_tokens=100, messages=user("Hello")) as s:
        text = "".join(s.text_stream)
    assert text
    assert mock.last()["path"] == "/v1/responses"


def test_streams_through_a_quiet_provider(an, mock):
    for model in ("claude-haiku-4-5", "gpt-5.6-luna"):
        with an.messages.stream(model=model, max_tokens=100, messages=user("Hello [mock:silence=2500]")) as s:
            text = "".join(s.text_stream)
            final = s.get_final_message()
        assert text and final.stop_reason == "end_turn"


def test_tools(an, mock):
    tools = [{
        "name": "get_weather",
        "description": "Weather for a place",
        "input_schema": {"type": "object", "properties": {"location": {"type": "string"}}, "required": ["location"]},
    }]
    r = an.messages.create(model="claude-haiku-4-5", max_tokens=200, tools=tools, messages=user("Weather? [mock:fixture=tools-single]"))
    assert r.stop_reason == "tool_use"
    assert any(b.type == "tool_use" for b in r.content)
    r = an.messages.create(model="gpt-5.6-luna", max_tokens=200, tools=tools, messages=user("Weather? [mock:fixture=tools-function]"))
    assert any(b.type == "tool_use" for b in r.content)
    assert mock.last()["body"]["tools"][0]["type"] == "function"


def test_web_search_on_an_openai_model(an, mock):
    tools = [{"type": "web_search_20250305", "name": "web_search", "allowed_domains": ["blog.rust-lang.org"], "max_uses": 8}]
    with an.messages.stream(
        model="gpt-5.6-luna",
        max_tokens=1000,
        tools=tools,
        messages=user("Latest Rust? [mock:fixture=plan-web-search-sources-stream]"),
    ) as s:
        message = s.get_final_message()
    sent = mock.last()["body"]
    assert sent["tools"] == [{"type": "web_search", "filters": {"allowed_domains": ["blog.rust-lang.org"]}}]
    assert sent["max_tool_calls"] == 8
    assert "web_search_call.action.sources" in sent["include"]
    use = next(b for b in message.content if b.type == "server_tool_use")
    result = next(b for b in message.content if b.type == "web_search_tool_result")
    assert use.name == "web_search" and use.input["query"].startswith("Announcing Rust")
    assert result.tool_use_id == use.id
    assert all(r.url.startswith("https://blog.rust-lang.org/") for r in result.content)


def test_tool_search_on_an_openai_model(an, mock):
    schema = {"type": "object", "properties": {"query": {"type": "string"}}, "required": ["query"]}
    tools = [
        {"name": "ToolSearch", "description": "Load deferred tools", "input_schema": schema},
        {"name": "get_weather", "description": "Weather for a place", "input_schema": schema, "defer_loading": True},
    ]
    an.beta.messages.create(
        model="gpt-5.6-luna",
        max_tokens=200,
        betas=["advanced-tool-use-2025-11-20"],
        tools=tools,
        messages=user("Weather? [mock:fixture=tools-function]"),
    )
    assert [t["name"] for t in mock.last()["body"]["tools"]] == ["ToolSearch"]
    r = an.beta.messages.create(
        model="gpt-5.6-luna",
        max_tokens=200,
        betas=["advanced-tool-use-2025-11-20"],
        tools=tools,
        messages=[
            {"role": "user", "content": "Weather?"},
            {"role": "assistant", "content": [{"type": "tool_use", "id": "toolu_1", "name": "ToolSearch", "input": {"query": "weather"}}]},
            {"role": "user", "content": [
                {"type": "tool_result", "tool_use_id": "toolu_1", "content": [{"type": "tool_reference", "tool_name": "get_weather"}]},
                {"type": "text", "text": "Go on. [mock:fixture=tools-function]"},
            ]},
        ],
    )
    assert any(b.type == "tool_use" for b in r.content)
    sent = mock.last()["body"]
    assert [t["name"] for t in sent["tools"]] == ["ToolSearch", "get_weather"]
    assert "defer_loading" not in sent["tools"][1]
    output = next(i for i in sent["input"] if i.get("type") == "function_call_output")
    assert output["output"] == "get_weather"


def test_images_and_pdfs(an, mock):
    content = [
        {"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": TINY_PNG}},
        {"type": "text", "text": "Describe. [mock:fixture=image-base64]"},
    ]
    r = an.messages.create(model="claude-haiku-4-5", max_tokens=100, messages=[{"role": "user", "content": content}])
    assert r.content
    content = [
        {"type": "document", "source": {"type": "base64", "media_type": "application/pdf", "data": TINY_PDF}},
        {"type": "text", "text": "Summarise. [mock:fixture=document-pdf-base64]"},
    ]
    r = an.messages.create(model="claude-haiku-4-5", max_tokens=100, messages=[{"role": "user", "content": content}])
    assert r.content


def test_thinking(an, mock):
    r = an.messages.create(
        model="claude-haiku-4-5",
        max_tokens=4000,
        thinking={"type": "enabled", "budget_tokens": 2048},
        messages=user("Think. [mock:fixture=thinking-enabled-budget]"),
    )
    assert any(b.type == "thinking" for b in r.content)
    assert mock.last()["body"]["thinking"]["budget_tokens"] == 2048
    an.messages.create(
        model="claude-sonnet-4-6",
        max_tokens=4000,
        thinking={"type": "adaptive"},
        output_config={"effort": "low"},
        messages=user("Think. [mock:fixture=thinking-adaptive-effort]"),
    )
    assert mock.last()["body"]["thinking"]["type"] == "adaptive"


def test_count_tokens(an, mock):
    r = an.messages.count_tokens(model="claude-haiku-4-5", messages=user("Hi"))
    assert r.input_tokens > 0
    r = an.messages.count_tokens(model="gpt-5.6-luna", messages=user("Hi"))
    assert r.input_tokens > 0
    assert mock.last()["path"] == "/v1/responses/input_tokens"


def test_models(an, install):
    ids = [m.id for m in an.models.list()]
    assert "claude-haiku-4-5" in ids and "gpt-5.6-luna" in ids and "chat-default" in ids
    m = an.models.retrieve("claude-haiku-4-5")
    assert m.display_name == "Claude Haiku 4.5 (latest)"
    with pytest.raises(anthropic.NotFoundError):
        an.models.retrieve("claude-opus-9")


def test_readable_thinking_from_openai_for_an_anthropic_app(an, mock):
    with an.messages.stream(
        model="gpt-5.4-mini",
        max_tokens=2000,
        thinking={"type": "enabled", "budget_tokens": 1024},
        messages=[{"role": "user", "content": "17 * 24? [mock:fixture=reasoning-summary-stream]"}],
    ) as s:
        message = s.get_final_message()
    sent = mock.last()["body"]
    assert sent["reasoning"] == {"effort": "low", "summary": "auto"}
    thinking = [b for b in message.content if b.type == "thinking"]
    assert thinking and "Multiplying 17 by 24" in thinking[0].thinking
    assert thinking[0].signature.startswith("kpp:reasoning:v1:")


def test_usage_says_the_cost(an):
    for model in ("claude-haiku-4-5", "gpt-5.6-luna"):
        raw = an.messages.with_raw_response.create(model=model, max_tokens=100, messages=user("Hello"))
        r = raw.parse()
        assert r.usage.input_tokens > 0 and r.usage.output_tokens > 0, model
        assert r.usage.cost > 0, model
        assert float(raw.headers["kaeso-cost"]) == r.usage.cost, model

        with an.messages.stream(model=model, max_tokens=100, messages=user("Hello")) as s:
            events = list(s)
            final = s.get_final_message()
        costs = [e.usage.cost for e in events if e.type == "message_delta"]
        assert len(costs) == 1 and costs[0] > 0, model
        assert final.usage.output_tokens > 0, model
        started = next(e for e in events if e.type == "message_start")
        assert "cost" not in (started.message.usage.model_extra or {}), model


def batch_request(custom_id: str, text: str) -> dict:
    return {
        "custom_id": custom_id,
        "params": {"model": "claude-haiku-4-5", "max_tokens": 100, "messages": user(text)},
    }


def test_message_batches(an, mock, install):
    batch = an.messages.batches.create(
        requests=[batch_request(f"e2e-batch-{n}", text) for n, text in enumerate(["Say blue.", "Say green."])]
    )
    assert batch.id.startswith("msgbatch_") and batch.processing_status == "in_progress"
    sent = mock.last()
    assert sent["path"] == "/v1/messages/batches"
    assert sent["headers"]["x-api-key"].startswith("sk-ant-test")
    assert [r["params"]["model"] for r in sent["body"]["requests"]] == ["claude-haiku-4-5"] * 2

    for _ in range(20):
        batch = an.messages.batches.retrieve(batch.id)
        if batch.processing_status == "ended":
            break
    assert batch.processing_status == "ended"
    assert batch.request_counts.succeeded == 2
    assert batch.results_url == f"{install.url}/v1/messages/batches/{batch.id}/results"

    results = {r.custom_id: r.result for r in an.messages.batches.results(batch.id)}
    assert sorted(results) == ["e2e-batch-0", "e2e-batch-1"]
    assert all(r.type == "succeeded" and r.message.usage.output_tokens > 0 for r in results.values())

    def logged() -> list:
        rows = install.http.get(f"{install.base}/logs", params={"limit": 100})
        assert rows.status_code == 200, rows.text
        return [r for r in rows.json()["data"] if (r.get("upstream_request_id") or "").startswith("e2e-batch-")]

    deadline = time.monotonic() + 30
    while len(logged()) < 2 and time.monotonic() < deadline:
        time.sleep(0.2)
    rows = logged()
    assert len(rows) == 2, "each result is its own request in the request log"
    assert all(r["status"] == 200 and r["model"] == "claude-haiku-4-5" and float(r["cost"]) > 0 for r in rows)

    for _ in range(50):
        try:
            deleted = an.messages.batches.delete(batch.id)
            break
        except anthropic.ConflictError:
            time.sleep(0.1)
    assert (deleted.id, deleted.type) == (batch.id, "message_batch_deleted")
    with pytest.raises(anthropic.NotFoundError):
        an.messages.batches.retrieve(batch.id)


def test_message_batches_page_both_ways_and_cancel(an, mock):
    ids = [an.messages.batches.create(requests=[batch_request(f"e2e-page-{n}", "Hi")]).id for n in range(3)]
    newest_first = [b.id for b in an.messages.batches.list(limit=1)]
    assert newest_first[:3] == ids[::-1], "auto-paging with after_id walks back"
    page = an.messages.batches.list(limit=1, before_id=ids[0])
    assert [b.id for b in page.data] == [ids[1]] and page.has_more
    assert [b.id for b in page.get_next_page().data] == [ids[2]]

    running = an.messages.batches.create(requests=[batch_request("e2e-cancel-0", "Hi [mock:batch-running]")])
    with pytest.raises(anthropic.BadRequestError):
        an.messages.batches.delete(running.id)
    canceling = an.messages.batches.cancel(running.id)
    assert canceling.processing_status == "canceling" and canceling.cancel_initiated_at is not None
    ended = an.messages.batches.retrieve(running.id)
    assert ended.processing_status == "ended" and ended.request_counts.canceled == 1
    assert [r.result.type for r in an.messages.batches.results(running.id)] == ["canceled"]

    with pytest.raises(anthropic.BadRequestError) as refused:
        an.messages.batches.create(
            requests=[batch_request("e2e-mixed-0", "Hi"), {**batch_request("e2e-mixed-1", "Hi"), "params": {
                "model": "claude-sonnet-4-6", "max_tokens": 10, "messages": user("Hi")}}]
        )
    assert "`requests.1`: It names another model" in refused.value.message

    for batch_id in [*ids, running.id]:
        for _ in range(50):
            try:
                an.messages.batches.delete(batch_id)
                break
            except anthropic.ConflictError:
                time.sleep(0.1)
        with pytest.raises(anthropic.NotFoundError):
            an.messages.batches.retrieve(batch_id)


def test_feedback_scores_a_request(an, install):
    raw = an.messages.with_raw_response.create(model="claude-haiku-4-5", max_tokens=50, messages=user("Hello"))
    request_id = raw.headers["kaeso-request-id"]
    stored = an.post("/v1/feedback", body={"request_id": request_id, "name": "accuracy", "score": 0.8}, cast_to=object)
    assert stored["object"] == "feedback" and stored["kind"] == "number" and stored["score"] == 0.8
    scores = install.http.get(f"{install.base}/logs/{request_id}/feedback").json()["data"]
    assert [(s["name"], s["score"], s["author_kind"]) for s in scores] == [("accuracy", 0.8, "key")]
    with pytest.raises(anthropic.BadRequestError):
        an.post("/v1/feedback", body={"request_id": request_id, "score": 1, "extra": True}, cast_to=object)


def test_a_library_prompt_fills_in_a_messages_request(an, install, mock):
    install.post(
        f"{install.base}/prompts",
        {
            "name": "e2e-reviewer",
            "version": {
                "messages": [
                    {"role": "system", "content": "Review {{language}} code."},
                    {"role": "user", "content": "Be brief."},
                    {"role": "assistant", "content": "Understood."},
                ],
                "labels": ["production"],
            },
        },
    )
    an.messages.create(
        model="claude-haiku-4-5",
        max_tokens=100,
        messages=[{"role": "user", "content": "fn main() {}"}],
        extra_headers={"kaeso-prompt": "e2e-reviewer@1", "kaeso-prompt-variables": '{"language": "Rust"}'},
    )
    sent = mock.last()["body"]
    assert sent["system"][0]["text"] == "Review Rust code."
    assert [m["role"] for m in sent["messages"]] == ["user", "assistant", "user"]
