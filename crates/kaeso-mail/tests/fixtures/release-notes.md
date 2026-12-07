Adds a prompt library, datasets and evals, hybrid post-quantum TLS and ML-DSA-87 signatures, and exactly-once usage and batch accounting.

### Highlights

- **Prompts, datasets and evals.** Projects keep versioned prompts that requests name, datasets of test requests, and evals that score a dataset against prompt versions or models. [#1681](https://github.com/logicplanes/kaeso/pull/1681), [#1688](https://github.com/logicplanes/kaeso/pull/1688), [#1689](https://github.com/logicplanes/kaeso/pull/1689)
- **Post-quantum cryptography.** Every TLS connection Kaeso opens prefers hybrid post-quantum key exchange, and KPMR and release signatures can carry ML-DSA-87. [#1675](https://github.com/logicplanes/kaeso/pull/1675), [#1683](https://github.com/logicplanes/kaeso/pull/1683)
- **Exact usage and batch accounting.** Usage held while a gateway stops is spooled and counted once, and OpenAI-format batch lines are recorded exactly once. [#1672](https://github.com/logicplanes/kaeso/pull/1672), [#1673](https://github.com/logicplanes/kaeso/pull/1673)

### Added

- In Live mode the request log shows the requests running now as rows of the log, with what each is doing (such as Starting, Streaming, Thinking or Falling back), a duration that counts up and, for streams, the output tokens counting up. When a request ends, its row takes its log entry in the same place, and a running row can be opened in the inspector. [#1679](https://github.com/logicplanes/kaeso/pull/1679)
- Each project can keep a library of prompts with numbered versions that never change and labels such as `production` that point at one version. Model requests name a prompt with the `kaeso-prompt` header (and `kaeso-prompt-variables`) or, in OpenAI Responses, the `prompt` field. The request log names the prompt and version, and each version shows its usage, cost and feedback scores. Two new rights control viewing and managing prompts. [#1681](https://github.com/logicplanes/kaeso/pull/1681)
- Projects can keep datasets of test requests with what a good reply holds, added by hand, uploaded as JSON Lines or copied from the request log, one request or every request a log filter keeps. Datasets can be exported as JSON Lines. Three new rights control viewing, managing and adding from the request log, and the console gets a Datasets page. [#1688](https://github.com/logicplanes/kaeso/pull/1688)
- Evals send each item of a dataset to up to 8 candidates, each a model with an optional prompt version, as the member who started it, and score the replies with scorers such as `exact_match`, `contains`, `regex`, `valid_json`, `json_schema` and `judge`. The console shows per candidate the pass rate and mean of each scorer, cost, tokens and time, and every candidate's reply per item. A run is estimated before it starts and can be cancelled; the request log records these calls with source `eval`. Two new rights control viewing and running evals. [#1689](https://github.com/logicplanes/kaeso/pull/1689)
- **Documentation:** A new Post-quantum cryptography page says what Kaeso protects against a quantum computer, what depends on other parties such as certificates, providers and load balancers, and how to check an install. [#1687](https://github.com/logicplanes/kaeso/pull/1687)

### Changed

- Media models whose unit prices depend on a video mode, an image style, voice control, an input video, the pixel count or a clip's length, or that bill video tokens or a realtime session's length, are billed at their real prices. KPMR publishes these prices in a new list that older gateways never read, so they keep those models unpriced. The model sheet in the console names the new conditions and units. [#1674](https://github.com/logicplanes/kaeso/pull/1674)

### Fixed

- Batches in OpenAI's format (`/v1/files` and `/v1/batches`) record each line exactly once, even when settling stops halfway or gateways of two releases run side by side. Outputs larger than `body_limits.provider_response` can now be settled and downloaded. A project with a reply-phase guardrail can no longer upload a batch file or create a batch, and a batch takes a file only while every request guardrail the project uses now has checked it; otherwise creating it fails with `param: input_file_id`, which includes files uploaded by earlier releases. [#1672](https://github.com/logicplanes/kaeso/pull/1672)
- Usage a gateway cannot write to PostgreSQL while it stops is retried for up to 10 seconds, then kept in a spool file in `usage.spool_dir` (`KAESO_USAGE_SPOOL_DIR`, default `/var/lib/kaeso/spool`, or `off`) and counted once when the next gateway starts. The Compose, Coolify, Dokploy and CapRover templates get a spool volume, Helm an `emptyDir` by default, and ECS Fargate, Cloud Run, Fly, Render, Railway and DigitalOcean App Platform have the spool off. New counters are `kaeso_usage_rows_spooled_total` and `kaeso_usage_rows_replayed_total`. [#1673](https://github.com/logicplanes/kaeso/pull/1673)
- Chat requests that send audio as a data URL in `input_audio`, as QwenCloud's ASR models take it, are read as audio, so they are priced by their length and held to spend budgets. A link in `data` and a data URL of something other than audio stay unknown parts. [#1677](https://github.com/logicplanes/kaeso/pull/1677)
- A Chat Completions stream that breaks before it finishes is logged with the token counts its provider sent so far, as the app's usage chunk shows them, instead of an estimate. Gemini apps get such a usage without a cost. [#1678](https://github.com/logicplanes/kaeso/pull/1678)
- Buttons at the foot of a dialog stay where they are while the dialog grows or shrinks, so a click on one during the resize is no longer lost. [#1684](https://github.com/logicplanes/kaeso/pull/1684)
- Codex keeps working on Grok and other Responses providers without freeform tools after an `apply_patch` call, instead of every later request getting a 422. Their history items `custom_tool_call` and `custom_tool_call_output` are sent as `function_call` and `function_call_output`; OpenAI still gets the items as sent. [#1686](https://github.com/logicplanes/kaeso/pull/1686)
- **Gateway:** `POST /v1/feedback`, and reading, setting or removing a score in the console, no longer answer 404 for a request that has finished while the gateway is still writing its log entry. [#1671](https://github.com/logicplanes/kaeso/pull/1671)

### Security

- Every TLS connection Kaeso opens prefers hybrid post-quantum key exchange (`X25519MLKEM768`), with classical groups as fallback. The Compose front door also accepts clients that offer only P-384, and the AWS template's load balancer uses the `ELBSecurityPolicy-TLS13-1-2-PQ-2025-09` policy. `kaeso-instance tls check` shows what an address settles on, and `kaeso_tls_key_exchanges_total` counts the groups used. [#1675](https://github.com/logicplanes/kaeso/pull/1675)
- The KPMR catalogue and release manifests can carry ML-DSA-87 signatures beside Ed25519. An install that trusts an ML-DSA-87 key requires its signature, while an install that trusts only the Ed25519 key reads the catalogue as before. `KAESO_KPMR_PUBLIC_KEYS` accepts keys that name their algorithm, and the built-in release key list is empty for now, so the updater's checks are unchanged. [#1683](https://github.com/logicplanes/kaeso/pull/1683)

**Contributors:** @dvnold

[Full changelog](https://kaeso.app/changelog/0.7.5-rc.10) · [v0.7.5-rc.9...v0.7.5-rc.10](https://github.com/logicplanes/kaeso/compare/v0.7.5-rc.9...v0.7.5-rc.10)

