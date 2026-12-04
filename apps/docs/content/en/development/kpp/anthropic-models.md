---
title: Anthropic model listings
nav: Anthropic models
description: How Anthropic's model listing maps to KPP and back.
order: 4
---

The [Anthropic Messages](anthropic-messages.md) codec serves `GET /v1/models` and `GET /v1/models/{model_id}` in Anthropic's shape. An app's request is Anthropic when it carries `anthropic-version` (`dispatch::models_dialect`, see [model listings](codec-design.md#model-listings)).

- **Code:** `anthropic_messages/models.rs`
- **Fixtures:** `crates/kaeso-codecs/fixtures/anthropic_messages/models/`
- **Sources:** the [list models](https://platform.claude.com/docs/en/api/models/list.md) and [get a model](https://platform.claude.com/docs/en/api/models/retrieve.md) pages, the SDK's `types/model_info.py`, `model_list_params.py`, `model_capabilities.py` and `model_line.py`, and the spec's `ModelInfo` and `ListResponse_ModelInfo_`

The spec's shapes have no `lifecycle`, `deprecated_at`, `retires_at` or `line`, and no `lifecycle` query parameter. The documentation and the SDK win. Every field the encoder would otherwise fill with a default is decoded as optional, with its absence kept (form `none`), so both shapes round-trip.

## Query parameters

`decode_models_query` turns the query string into a `ModelsQuery`.

| Parameter | KPP | Notes |
|---|---|---|
| `limit` | `limit` | Digits only (no sign), 1 to 1000, once; anything else → `InvalidRequest` (param `limit`). When it is absent, the gateway passes the documented default of 20 to `ModelList::page`. |
| `after_id`, `before_id` | `after_id`, `before_id` | Non-empty, once each; both together → `InvalidRequest` (param `before_id`). An id that is not in the filtered, de-duplicated listing → `InvalidRequest` from `ModelList::page` (param `after_id` or `before_id`), rather than an empty page that would end an app's paging silently; a cursor filtered out by `lifecycle` counts as unknown. |
| `lifecycle[]` (what the SDK sends: `Querystring(array_format="brackets")`), `lifecycle` (repeated) | `lifecycle` | `active`, `deprecated`, `retired`; up to 3 values (`maxItems: 3`). Any other value, including a comma-separated `active,deprecated`, → `InvalidRequest` (param `lifecycle`). An empty list → the default of `ModelList::page` (`active` and `deprecated`). |
| any other parameter (such as `beta=true` from `client.beta.models`) | extras `query.<name>` | A string, or an array of strings when repeated. |

Names and values are percent-decoded (`+` is a space); a malformed escape or a result that is not UTF-8 → `InvalidRequest`. The `{model_id}` path segment also arrives percent-encoded; the gateway's router decodes it, since the codecs never see paths. Headers (`anthropic-beta`, `anthropic-workspace-id`) are not part of the query.

## Model info

`ModelInfo` on the wire and `kaeso_kpp::ModelInfo` in KPP.

| Wire field | KPP | Encoded when KPP has no value |
|---|---|---|
| `id` | `id` | (required) |
| `type` (`"model"`) | form `type`, only when it differs | `"model"` |
| `display_name` | `display_name` | the `id` |
| `created_at` (RFC 3339) | `created_at` (Unix seconds) | `"1970-01-01T00:00:00Z"`: the documentation says `created_at` "may be set to an epoch value if the release date is unknown" |
| `lifecycle` | `lifecycle` (`Other(s)` for undocumented values) | `"active"` (the documented default) |
| `deprecated_at`, `retires_at` (RFC 3339 or `null`) | `deprecated_at`, `retires_at` | `null` |
| `max_input_tokens`, `max_tokens` (or `null`) | `context_window`, `max_output_tokens` | `null` |
| `capabilities` (`ModelCapabilities` or `null`) | extras field `capabilities` | `null` |
| `line` (`ModelLine` or `null`) | extras field `line` | `null` |
| unknown keys | extras fields | |

`capabilities` and `line` are extras, not typed KPP fields. `ModelCapabilities` is a large, fast-growing tree of Anthropic feature names (batches, citations, effort levels, thinking types, server tools, context-management strategies) with no counterpart in any other dialect. `line` is an Anthropic product family (`opus`, `sonnet`, …), which the documentation says not to infer from the `id`. KPP would only carry them through for Anthropic apps, and extras already do that byte for byte.

**Dates.** An RFC 3339 `date-time` becomes Unix seconds (offsets applied, sub-second digits cut, `T` and `Z` in either case) and is written back as `YYYY-MM-DDTHH:MM:SSZ`. A received spelling this would not reproduce (`.117Z`, `-07:00`, `t`) is kept in form `spelling` and written again as long as it still means the same second. Dates that can't be parsed and dates before 1970 → `ProviderError`. The second `:60` is accepted in any minute; it counts as the first second of the next minute and its spelling is kept. A KPP time after `9999-12-31T23:59:59Z` can't be written in RFC 3339, which has four-digit years; this happens with an OpenAI-compatible `created` in milliseconds. `created_at` then gets the epoch, the documented unknown value, and `deprecated_at` and `retires_at` get `null`.

**Absent or `null`.** A field received absent, or `null` where the default above is a value, is recorded in form `none` and written the same way. This lets the older spec shape without `lifecycle` round-trip. `capabilities` and `line` absent on an Anthropic model stay absent.

## Model lists

`ListResponse[ModelInfo]` on the wire and `ModelList` in KPP.

| Wire field | KPP | Encoded |
|---|---|---|
| `data` | `models` | |
| `has_more` | `has_more` | `false` when not set (absent or `null` is kept in form `none`) |
| `first_id`, `last_id` | derived from `models` | The first and last model id, `null` for an empty page. A received value that differs from the derived one (the documentation's example sends the placeholders `"first_id"` and `"last_id"`) is kept in form `first_id` or `last_id` together with the id it was received for, and written again only while the page still starts or ends with that model. |
| unknown keys | extras fields | |

Lossy towards Anthropic apps: `owned_by` (OpenAI) has no field here, and extras from other dialects are left out ([replies](cross-format.md#replies)). A model from another dialect gets the defaults above (`display_name` is the id, `lifecycle: "active"`, `capabilities: null`, `line`, `max_*` and dates `null`).

On the egress side, these functions build requests and read replies:

- `encode_model_request` builds `GET /v1/models/{model_id}` with `anthropic-version: 2023-06-01` and no body. This request also resolves an alias such as `claude-sonnet-4-5` (the [get a model](https://platform.claude.com/docs/en/api/models/retrieve.md) page).
- `encode_models_request` builds `GET /v1/models` with the same header and the query's `limit`, `after_id`, `before_id` and `lifecycle[]`, each value percent-encoded. Any other parameter is `Unsupported`.
- `decode_models` and `decode_model` take a provider's reply. A status other than 2xx goes to `decode_error`.

Decoded extras carry the origin `anthropic_messages` without a provider, because these functions take no `EgressCtx`. The id `.` or `..` is `InvalidRequest`, because URL parsers drop such a segment even when it is percent-encoded.
