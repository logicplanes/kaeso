import { describe, expect, it } from "vitest";
import { requestsOf } from "./requests";

describe("the requests behind a group", () => {
  it.each([
    [{ project: "proj_a", model: "openai/gpt-6.2-sol" }, { model: "openai/gpt-6.2-sol" }],
    [{ member: "service_account:sa_ci" }, { member: "sa:sa_ci" }],
    [{ route: "openai_chat:openai_responses:openai" }, { ingress: "openai_chat", egress: "openai_responses", provider: "openai" }],
    [{ source: "src_1" }, { source_id: "src_1" }],
    [{ key: "key_1" }, { key: "key_1" }],
    [{ key: "playground" }, { source: "playground" }],
    [{ key: "source:src_1" }, { source_id: "src_1" }],
    [{ error_kind: "timeout" }, { error: "timeout" }],
    [{ branch: "acme/shop:main" }, { repository: "acme/shop", branch: "main" }],
    [{ branch: ":main" }, { branch: ":main" }],
  ])("%o stand in the log under %o", (only, filters) => expect(requestsOf(only)).toEqual(filters));

  it.each([{ client: "" }, { billed_to: "cred_1" }, { route: "::openai" }, { source: "gateway" }])("%o can't be narrowed to in the log", (only) =>
    expect(requestsOf(only)).toBeUndefined(),
  );
});
