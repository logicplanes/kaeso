import openai
import pytest
from websockets.exceptions import InvalidStatus

MODEL = "gpt-realtime-2.1"


def ask(connection, text: str) -> None:
    connection.conversation.item.create(
        item={"type": "message", "role": "user", "content": [{"type": "input_text", "text": text}]}
    )


def test_a_realtime_session_answers_in_text(oa, install, mock):
    with oa.realtime.connect(model=MODEL) as connection:
        created = connection.recv()
        assert created.type == "session.created" and created.session.type == "realtime"
        connection.session.update(session={"type": "realtime", "output_modalities": ["text"]})
        assert connection.recv().type == "session.updated"
        ask(connection, "Say hello in one short sentence.")
        connection.response.create(response={"output_modalities": ["text"]})
        text, done = "", None
        for event in connection:
            if event.type == "response.output_text.delta":
                text += event.delta
            elif event.type == "response.done":
                done = event
                break
    assert text == "Hello from the mock."
    assert done.response.status == "completed"
    assert done.response.usage.input_tokens > 0 and done.response.usage.output_tokens > 0
    opened = [r for r in mock.received() if r["path"] == "/v1/realtime" and r["method"] == "GET"]
    assert len(opened) == 1
    assert opened[0]["headers"]["authorization"] == "Bearer sk-test-openai-e2e-credential"
    assert all(install.key not in str(r) for r in mock.received())


def test_a_realtime_session_answers_in_audio(oa):
    with oa.realtime.connect(model=MODEL) as connection:
        assert connection.recv().type == "session.created"
        connection.input_audio_buffer.append(audio="AAAA")
        connection.input_audio_buffer.commit()
        connection.response.create()
        audio, done = 0, None
        for event in connection:
            if event.type == "response.output_audio.delta":
                audio += len(event.delta)
            elif event.type == "response.done":
                done = event
                break
    assert audio > 0
    assert done.response.usage.output_token_details.audio_tokens > 0


def test_a_provider_error_reaches_the_app_without_its_key(oa):
    with oa.realtime.connect(model=MODEL) as connection:
        assert connection.recv().type == "session.created"
        ask(connection, "[mock:error]")
        event = connection.recv()
    assert event.type == "error" and event.error.message
    assert "sk-[redacted]" in event.error.message and "sk-proj" not in event.model_dump_json()


def test_a_model_outside_the_keys_access_is_refused(install):
    narrow = openai.OpenAI(base_url=f"{install.url}/v1", api_key=install.narrow_key, max_retries=0)
    with pytest.raises(InvalidStatus) as e:
        with narrow.realtime.connect(model=MODEL):
            pass
    assert e.value.response.status_code == 404
    assert b"does not exist or this key may not use it" in e.value.response.body


def test_a_model_that_is_not_a_realtime_model_is_refused(oa):
    with pytest.raises(InvalidStatus) as e:
        with oa.realtime.connect(model="gpt-5.6-luna"):
            pass
    assert e.value.response.status_code == 400
    assert b'"invalid_request_error"' in e.value.response.body


def test_a_changed_model_gets_an_error_event_and_the_session_goes_on(oa):
    with oa.realtime.connect(model=MODEL) as connection:
        assert connection.recv().type == "session.created"
        connection.session.update(
            session={"type": "realtime", "model": "gpt-5.6-luna"}, event_id="event_change_model"
        )
        event = connection.recv()
        assert event.type == "error" and event.error.type == "invalid_request_error"
        assert event.error.param == "session.model"
        assert event.error.event_id == "event_change_model"
        connection.session.update(session={"type": "realtime", "output_modalities": ["text"]})
        assert connection.recv().type == "session.updated"
