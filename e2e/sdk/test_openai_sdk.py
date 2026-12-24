import base64
import json
from pathlib import Path

import httpx
import openai
import pytest
from openai.types import CompletionUsage
from openai.types.chat import ChatCompletionChunk

from test_anthropic_sdk import TINY_PDF, TINY_PNG


def user(text: str) -> list:
    return [{"role": "user", "content": text}]


def test_chat_completions(oa, mock):
    r = oa.chat.completions.create(model="gpt-5.6-luna", messages=user("Hello"))
    assert r.object == "chat.completion" and r.choices[0].message.content
    sent = mock.last()
    assert sent["path"] == "/v1/responses"
    assert sent["headers"]["authorization"] == "Bearer sk-test-openai-e2e-credential"


def test_chat_to_an_anthropic_model(oa, mock):
    r = oa.chat.completions.create(model="claude-haiku-4-5", messages=user("Hello"))
    assert r.choices[0].message.content
    sent = mock.last()
    assert sent["path"] == "/v1/messages"
    assert sent["body"]["max_tokens"] == 64000


def test_chat_streaming(oa, mock):
    chunks = list(oa.chat.completions.create(model="claude-haiku-4-5", messages=user("Hello"), stream=True))
    assert "".join(c.choices[0].delta.content or "" for c in chunks if c.choices)
    chunks = list(oa.chat.completions.create(
        model="gpt-5.6-luna", messages=user("Hello"), stream=True, stream_options={"include_usage": True}
    ))
    assert chunks[-1].usage is not None


def test_responses(oa, mock):
    r = oa.responses.create(model="gpt-5.6-luna", input="Hello")
    assert r.output_text
    r = oa.responses.create(model="claude-haiku-4-5", input="Hello")
    assert r.output_text
    assert mock.last()["path"] == "/v1/messages"
    with oa.responses.stream(model="gpt-5.6-luna", input="Hello") as s:
        events = [e.type for e in s]
    assert "response.completed" in events


def test_streams_through_a_quiet_provider(oa, mock):
    chunks = list(oa.chat.completions.create(
        model="claude-haiku-4-5", messages=user("Hello [mock:silence=2500]"), stream=True
    ))
    assert "".join(c.choices[0].delta.content or "" for c in chunks if c.choices)
    with oa.responses.stream(model="claude-haiku-4-5", input="Hello [mock:silence=2500]") as s:
        events = [e.type for e in s]
    assert "response.completed" in events


def test_tools(oa, mock):
    tools = [{
        "type": "function",
        "function": {
            "name": "get_weather",
            "parameters": {"type": "object", "properties": {"location": {"type": "string"}}, "required": ["location"]},
        },
    }]
    r = oa.chat.completions.create(model="claude-haiku-4-5", tools=tools, messages=user("Weather? [mock:fixture=tools-single]"))
    assert r.choices[0].finish_reason == "tool_calls"
    assert r.choices[0].message.tool_calls
    r = oa.responses.create(
        model="gpt-5.6-luna",
        input="Weather? [mock:fixture=tools-function]",
        tools=[{"type": "function", "name": "get_weather", "parameters": tools[0]["function"]["parameters"]}],
    )
    assert any(o.type == "function_call" for o in r.output)


def test_images_and_pdfs(oa, mock):
    content = [
        {"type": "text", "text": "Describe."},
        {"type": "image_url", "image_url": {"url": f"data:image/png;base64,{TINY_PNG}"}},
    ]
    r = oa.chat.completions.create(model="claude-haiku-4-5", messages=[{"role": "user", "content": content}])
    assert r.choices[0].message.content
    assert mock.last()["body"]["messages"][0]["content"][1]["type"] == "image"
    content = [
        {"type": "text", "text": "Summarise."},
        {"type": "file", "file": {"filename": "a.pdf", "file_data": f"data:application/pdf;base64,{TINY_PDF}"}},
    ]
    r = oa.chat.completions.create(model="gpt-5.6-luna", messages=[{"role": "user", "content": content}])
    assert r.choices[0].message.content


def test_reasoning(oa, mock):
    r = oa.responses.create(model="gpt-5.4-mini", input="Think. [mock:fixture=reasoning-encrypted]", reasoning={"effort": "high"})
    assert any(o.type == "reasoning" for o in r.output)
    assert mock.last()["body"]["reasoning"]["effort"] == "high"
    oa.chat.completions.create(model="claude-haiku-4-5", messages=user("Think."), reasoning_effort="low")
    thinking = mock.last()["body"]["thinking"]
    assert thinking["type"] == "enabled" and thinking["budget_tokens"] == 2048
    r = oa.chat.completions.with_raw_response.create(model="gpt-5.4-mini", messages=user("Think."), reasoning_effort="max")
    assert r.headers.get("kaeso-adapted") == "reasoning_effort"
    assert mock.last()["body"]["reasoning"]["effort"] == "xhigh", "the nearest level gpt-5.4-mini lists"


def test_reasoning_summaries_from_claude_through_a_tool_loop(oa, mock):
    tools = [{"type": "function", "name": "get_weather", "description": "Weather in a city",
              "parameters": {"type": "object", "properties": {"city": {"type": "string"}}, "required": ["city"]}}]
    deltas = []
    with oa.responses.stream(
        model="claude-sonnet-4-6",
        input="Aurora tonight? [mock:fixture=thinking-redacted]",
        tools=tools,
        reasoning={"effort": "medium", "summary": "auto"},
        include=["reasoning.encrypted_content"],
        store=False,
    ) as s:
        for event in s:
            if event.type == "response.reasoning_summary_text.delta":
                deltas.append(event.delta)
        response = s.get_final_response()
    sent = mock.last()["body"]
    assert sent["thinking"] == {"type": "adaptive", "display": "summarized"}
    assert sent["output_config"] == {"effort": "medium"}
    reasoning = [o for o in response.output if o.type == "reasoning"]
    assert reasoning and reasoning[0].summary[0].text == "".join(deltas) != ""
    assert reasoning[0].encrypted_content.startswith("kpp:reasoning:v1:")
    call = next(o for o in response.output if o.type == "function_call")

    items = [{"role": "user", "content": "Aurora tonight?"}]
    items += [o.model_dump(exclude_none=True) for o in response.output]
    items.append({"type": "function_call_output", "call_id": call.call_id, "output": "clear skies"})
    oa.responses.create(model="claude-sonnet-4-6", input=items, tools=tools,
                        reasoning={"effort": "medium", "summary": "auto"}, store=False)
    turn = mock.last()["body"]["messages"][1]["content"]
    assert [b["type"] for b in turn] == ["thinking", "redacted_thinking", "tool_use"]
    assert turn[0]["signature"] and not turn[0]["signature"].startswith("kpp:")
    assert turn[2]["id"] == call.call_id


def test_token_counting(oa, mock):
    r = oa.responses.input_tokens.count(model="gpt-5.6-luna", input="Hello")
    assert r.input_tokens > 0
    r = oa.responses.input_tokens.count(model="claude-haiku-4-5", input="Hello")
    assert r.input_tokens > 0
    assert mock.last()["path"] == "/v1/messages/count_tokens"


def test_embeddings(oa, mock):
    r = oa.embeddings.create(model="text-embedding-3-small", input="hello")
    assert len(r.data[0].embedding) > 0
    with pytest.raises(openai.BadRequestError) as e:
        oa.embeddings.create(model="claude-haiku-4-5", input="hello")
    assert "cannot create embeddings" in str(e.value)


def test_models(oa):
    ids = [m.id for m in oa.models.list()]
    assert {"gpt-5.6-luna", "claude-haiku-4-5", "chat-default"} <= set(ids)
    m = oa.models.retrieve("claude-haiku-4-5")
    assert m.owned_by == "anthropic" and m.created > 0
    with pytest.raises(openai.NotFoundError):
        oa.models.retrieve("gpt-9")


def test_usage_says_the_cost(oa):
    for model in ("gpt-5.6-luna", "claude-haiku-4-5"):
        raw = oa.chat.completions.with_raw_response.create(
            model=model, messages=[{"role": "user", "content": "Hello"}]
        )
        chat = raw.parse()
        assert chat.usage.total_tokens > 0, model
        assert chat.usage.cost > 0, model
        assert float(raw.headers["kaeso-cost"]) == chat.usage.cost, model
        assert chat.usage.model_extra.keys() == {"cost"}, model

        r = oa.responses.create(model=model, input="Hello")
        assert r.usage.total_tokens > 0 and r.usage.cost > 0, model

        chunks = list(
            oa.chat.completions.create(
                model=model,
                messages=[{"role": "user", "content": "Hello"}],
                stream=True,
                stream_options={"include_usage": True},
            )
        )
        costs = [c.usage.cost for c in chunks if c.usage is not None]
        assert len(costs) == 1 and costs[0] > 0, model

        with oa.responses.stream(model=model, input="Hello") as s:
            final = s.get_final_response()
        assert final.usage.cost > 0, model


def test_a_project_turns_the_cost_in_usage_off(oa, install):
    def turn(enabled: bool):
        r = install.http.patch(f"{install.base}/usage-cost", json={"enabled": enabled})
        assert r.status_code == 200, r.text

    turn(False)
    try:
        raw = oa.chat.completions.with_raw_response.create(
            model="gpt-5.6-luna", messages=[{"role": "user", "content": "Hello"}]
        )
        assert not raw.parse().usage.model_extra
        assert float(raw.headers["kaeso-cost"]) > 0
    finally:
        turn(True)


GROK_BUILD_REQUEST = (
    Path(__file__).resolve().parents[2]
    / "crates/kaeso-codecs/fixtures/openai_chat/requests/cursor-tool-call-replay.json"
)


def stream_chunks(install, body: dict) -> list[dict]:
    chunks = []
    with httpx.stream(
        "POST",
        f"{install.url}/v1/chat/completions",
        json=body,
        headers={"authorization": f"Bearer {install.key}"},
        timeout=30,
    ) as r:
        assert r.status_code == 200, r.read()
        for line in r.iter_lines():
            if line.startswith("data: ") and line != "data: [DONE]":
                chunks.append(json.loads(line.removeprefix("data: ")))
    return chunks


@pytest.mark.parametrize("model", ["claude-haiku-4-5", "gpt-5.6-luna"])
def test_a_grok_build_style_client_reads_the_cost_from_the_last_chunk(install, model):
    body = json.loads(GROK_BUILD_REQUEST.read_text())
    body["model"] = model
    chunks = stream_chunks(install, body)
    known = set(CompletionUsage.model_fields)
    with_usage = [c for c in chunks if c.get("usage")]
    for c in chunks:
        ChatCompletionChunk.model_validate(c)
    assert with_usage == [chunks[-1]], model
    usage = chunks[-1]["usage"]
    assert usage["cost"] > 0, usage
    assert set(usage) - known == {"cost"}, usage
    assert chunks[-1]["choices"] == []


def test_a_strict_client_reads_a_project_without_the_cost(install):
    class Strict(CompletionUsage):
        model_config = {"extra": "forbid"}

    body = json.loads(GROK_BUILD_REQUEST.read_text())
    body["model"] = "claude-haiku-4-5"
    def turn(on: bool) -> None:
        r = install.http.patch(f"{install.base}/usage-cost", json={"enabled": on})
        assert r.status_code == 200, r.text

    turn(False)
    try:
        Strict.model_validate(stream_chunks(install, body)[-1]["usage"])
    finally:
        turn(True)
    with pytest.raises(Exception, match="cost"):
        Strict.model_validate(stream_chunks(install, body)[-1]["usage"])


def test_feedback_scores_a_request(oa, install):
    raw = oa.chat.completions.with_raw_response.create(model="claude-haiku-4-5", messages=user("Hello"))
    request_id = raw.headers["kaeso-request-id"]
    first = oa.post("/feedback", body={"request_id": request_id, "name": "helpful", "score": True}, cast_to=object)
    assert first["object"] == "feedback" and first["request_id"] == request_id and first["score"] == 1
    oa.post(
        "/feedback",
        body={"request_id": request_id, "name": "helpful", "score": 0.25, "comment": "Half right", "user": "ada"},
        cast_to=object,
    )
    scores = install.http.get(f"{install.base}/logs/{request_id}/feedback").json()["data"]
    assert [(s["name"], s["score"], s["kind"], s["comment"], s["user"]) for s in scores] == [
        ("helpful", 0.25, "number", "Half right", "ada")
    ]
    with pytest.raises(openai.BadRequestError) as refused:
        oa.post("/feedback", body={"request_id": request_id, "score": 2}, cast_to=object)
    assert refused.value.param == "score"
    with pytest.raises(openai.NotFoundError) as unknown:
        oa.post("/feedback", body={"request_id": "req_01m7h88803ep3sk3rt84ynzy2c", "score": 1}, cast_to=object)
    assert unknown.value.param == "request_id"


def test_a_library_prompt_fills_in_chat_and_responses_requests(oa, install, mock):
    install.post(
        f"{install.base}/prompts",
        {
            "name": "e2e-support",
            "version": {
                "messages": [{"role": "system", "content": "You answer mail for {{company}}."}],
                "settings": {"model": "gpt-5.6-luna"},
                "labels": ["production"],
            },
        },
    )
    raw = oa.chat.completions.with_raw_response.create(
        model="claude-haiku-4-5",
        messages=user("Where is my parcel?"),
        extra_headers={"kaeso-prompt": "e2e-support", "kaeso-prompt-variables": json.dumps({"company": "Ünïcode Ltd"})},
    )
    assert raw.http_response.status_code == 200
    assert mock.last()["body"]["system"][0]["text"] == "You answer mail for Ünïcode Ltd."

    oa.responses.create(prompt={"id": "e2e-support", "variables": {"company": "Acme"}}, input="Hi")
    sent = mock.last()["body"]
    assert sent["model"] == "gpt-5.6-luna" and "prompt" not in sent
    assert "You answer mail for Acme." in json.dumps(sent)

    with pytest.raises(openai.BadRequestError) as refused:
        oa.chat.completions.create(
            model="claude-haiku-4-5", messages=user("Hi"), extra_headers={"kaeso-prompt": "e2e-support"}
        )
    assert refused.value.param == "kaeso-prompt-variables.company"
