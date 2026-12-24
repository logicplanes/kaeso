# `fixtures/gemini/streams`

| file | what it covers | provenance |
|---|---|---|
| `recorded-stream-text.sse` | text in chunks, then an empty text part with the thought signature and `finishReason` | RECORDED.md |
| `stream-usage-cost.sse` | `recorded-stream-text.sse` as Kaeso answers it with the request's cost: `cost`, `costPartial`, `costCurrency` and `costInCurrency` in the last chunk's `usageMetadata` | written for Kaeso: the base fixture with the cost members Kaeso adds; `cost` as in OpenRouter's usage accounting, https://openrouter.ai/docs/cookbook/administration/usage-accounting |
| `recorded-stream-thinking.sse` | `includeThoughts` with no thought parts streamed | RECORDED.md |
| `recorded-stream-thinking-high.sse` | a thought part, then text, `gemini-3.5-flash-lite` | RECORDED.md |
| `recorded-stream-speech.sse` | 16 chunks of 16-bit PCM speech, then an empty text part with `finishReason`, `gemini-3.8-flash-lite-tts` | RECORDED.md |
| `recorded-stream-tools.sse` | two function calls in two chunks, the first with the thought signature | RECORDED.md |
| `counts-on-the-last-chunk.sse` | text in chunks whose `usageMetadata` holds only `trafficType`, or the cached tokens beside it, with the token counts on the last one, as Gemini Enterprise Agent Platform streams | **Constructed**: `trafficType` from its [`UsageMetadata`](https://cloud.google.com/vertex-ai/generative-ai/docs/reference/rest/v1/GenerateContentResponse#UsageMetadata), read 2026-12-24; which chunk counts follows public reports of its streams, not a recording |
