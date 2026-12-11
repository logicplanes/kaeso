# `openai_videos/providers/togetherai`

Together AI's video API, `POST /v2/videos` and `GET /v2/videos/{id}`. Nothing here is recorded.

| file | what it covers | provenance |
|---|---|---|
| `requests/create-frames.json` | a request Kaeso sends | doc: https://docs.together.ai/reference/create-videos (read 2026-11-09) |
| `requests/create.json` | a request Kaeso sends | doc: https://docs.together.ai/reference/create-videos (read 2026-11-09) |
| `responses/completed.json` | a job as Together AI reports it, with `outputs.cost` in US dollars at Together's listed $0.10 for Wan 2.7 Text-to-Video | doc: https://docs.together.ai/reference/create-videos (read 2026-11-09), https://docs.together.ai/docs/inference/videos/overview and https://www.together.ai/pricing (read 2026-12-11) |
| `responses/failed.json` | a job as Together AI reports it | doc: https://docs.together.ai/reference/create-videos (read 2026-11-09) |
| `responses/in-progress.json` | a job as Together AI reports it | doc: https://docs.together.ai/reference/create-videos (read 2026-11-09) |
