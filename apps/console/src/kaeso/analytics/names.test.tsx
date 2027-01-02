import { screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ALL_ORG_RIGHTS, ORG, OTHER_PROJECT, PROJECT, signedIn, USER, withRights, without } from "~/test/fixtures";
import { credential, member, serviceAccount } from "~/test/fixtures/org";
import { apiKey, externalSource, projectData, projectMember, projectPath } from "~/test/fixtures/project";
import { usageSplit } from "~/test/fixtures/split";
import { apiError, on, page } from "~/test/network";
import { renderApp } from "~/test/render";

const PERIOD = "from=2026-10-06&to=2026-10-08&view=list";
const split = (path: string, keys: string[]) => on("GET", path, usageSplit(keys.map((key, i) => ({ key, cost: 90 - i }))));
/** What the rows of a list are called, in their order. */
const said = () =>
  screen
    .getAllByRole("row")
    .slice(1)
    .map((row) => row.firstElementChild?.textContent)
    // Without the letter that stands for a picture.
    .map((name) => name?.replace(/^(.)(?=\1)/, ""));
const inOrg = async (path: string, keys: string[]) => {
  split("orgs/:org/usage/split", keys);
  await renderApp(`/orgs/${ORG}/analytics/${path}?${PERIOD}`);
};
const inProject = async (path: string, keys: string[]) => {
  split("orgs/:org/projects/:project/usage/split", keys);
  await renderApp(`${projectPath("analytics")}${path}?${PERIOD}`);
};

describe("what an organization's groups are called", () => {
  beforeEach(() => {
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(1200);
    signedIn();
    projectData();
    on("GET", "orgs/:org/credentials", page([credential({ id: "cred_1", name: "Production" })]));
    on("GET", "orgs/:org/members", page([member({ user: { id: "usr_grace", name: "Grace Hopper" } }), member({ user: { id: USER, name: "Ada Okafor" } })]));
    on("GET", "orgs/:org/service-accounts", page([serviceAccount({ id: "sa_ci", name: "ci-runner", project_id: PROJECT })]));
  });

  it("people by name, the reader as such, a service account as one, and who left as former", async () => {
    await inOrg("members", ["user:usr_grace", `user:${USER}`, "service_account:sa_ci", "service_account:sa_gone", "user:usr_gone"]);
    await waitFor(() => expect(said()).toEqual(["Grace Hopper", "Ada Okafor (you)", "ci-runner (service account)", "Service account", "Former member"]));
  });

  it("people with the same name with their address", async () => {
    on(
      "GET",
      "orgs/:org/members",
      page([
        member({ user: { id: "usr_grace", name: "Grace Hopper", email: "grace@example.com" } }),
        member({ user: { id: "usr_other", name: "Grace Hopper", email: "other@example.com" } }),
        member({ user: { id: "usr_alan", name: "Alan Turing", email: "alan@example.com" } }),
      ]),
    );
    await inOrg("members", ["user:usr_grace", "user:usr_other", "user:usr_alan"]);
    await waitFor(() => expect(said()).toEqual(["Grace Hopper (grace@example.com)", "Grace Hopper (other@example.com)", "Alan Turing"]));
  });

  it("members by the end of their id for who may not see them", async () => {
    withRights(ALL_ORG_RIGHTS.filter((r) => r !== "members.view"));
    await inOrg("members", ["user:usr_grace"]);
    await waitFor(() => expect(said()).toEqual(["Member …_grace"]));
  });

  it("a member that couldn't be looked up is no former one", async () => {
    on("GET", "orgs/:org/members", apiError(500, "internal", "The database is away."));
    await inOrg("members", ["user:usr_grace"]);
    await waitFor(() => expect(said()).toEqual(["Member …_grace"]));
  });

  it("provider keys by name, a removed one as such, and none", async () => {
    await inOrg("provider-keys", ["cred_1", "cred_gone", "none"]);
    await waitFor(() => expect(said()).toEqual(["Production", "Removed key", "No provider key"]));
  });

  it("provider keys by the end of their id for who may not see them", async () => {
    withRights(ALL_ORG_RIGHTS.filter((r) => r !== "provider_credentials.view"));
    await inOrg("provider-keys", ["cred_production"]);
    await waitFor(() => expect(said()).toEqual(["Provider key …uction"]));
  });

  it.each([
    ["providers", ["openai", "anthropic"], ["OpenAI", "Anthropic"]],
    ["models", ["openai/gpt-6.2-sol", "openai", ""], ["gpt-6.2-sol", "No model", "No model"]],
    ["apps", ["codex_cli", ""], ["codex_cli", "No app"]],
    ["repositories", ["acme/shop", ""], ["acme/shop", "No repository"]],
    ["branches", ["acme/shop:main", ":fix", ""], ["acme/shop · main", "fix", "No branch"]],
    ["routes", ["openai_chat:openai_chat:openai", ""], ["Chat → Chat", "Route not recorded"]],
  ])("%s", async (path, keys, names) => {
    await inOrg(path, keys);
    await waitFor(() => expect(said()).toEqual(names));
  });

  it("kinds of failure, also one without a name", async () => {
    on("GET", "orgs/:org/usage/split", usageSplit(["rate_limited", ""].map((key, i) => ({ key, errors: 9 - i }))));
    await renderApp(`/orgs/${ORG}/analytics/failures?${PERIOD}&metric=errors`);
    await waitFor(() => expect(said()).toEqual(["Rate limited", "Other failures"]));
  });

  it("a project whose list couldn't load by the end of its id", async () => {
    on("GET", "orgs/:org/projects", apiError(500, "internal", "The database is away."));
    await inOrg("", [OTHER_PROJECT]);
    await waitFor(() => expect(said()).toEqual(["Project …upport"]));
  });
});

describe("what a project's groups are called", () => {
  beforeEach(() => {
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(1200);
    signedIn();
    projectData({
      keys: [apiKey({ id: "key_web", name: "checkout-web" })],
      members: [projectMember({ user: { id: "usr_grace", name: "Grace Hopper" } })],
      accounts: [serviceAccount({ id: "sa_ci", name: "ci-runner" })],
    });
    on("GET", "orgs/:org/projects/:project/identity-provider-tokens", { issuer: null, items: [{ id: "tok_1", name: "Deploy token" }] });
    on("GET", "orgs/:org/projects/:project/sources", page([externalSource({ id: "src_1", name: "Claude Code" })]));
  });

  it("keys by name, the Playground, a source and a token among them, and one that is gone by its id", async () => {
    await inProject("/keys", ["key_web", "playground", "source:src_1", "tok_1", "key_gone"]);
    await waitFor(() => expect(said()).toEqual(["checkout-web", "Playground", "Claude Code (source)", "Deploy token", "key_gone"]));
  });

  it("members and service accounts as its other pages do", async () => {
    await inProject("/members", ["user:usr_grace", "service_account:sa_ci"]);
    await waitFor(() => expect(said()).toEqual(["Grace Hopper", "ci-runner (service account)"]));
  });

  it("sources, the gateway among them", async () => {
    await inProject("/sources", ["gateway", "src_1", "src_gone"]);
    await waitFor(() => expect(said()).toEqual(["Gateway", "Claude Code", "A source"]));
  });

  it("asks for no tokens where the reader may not see keys", async () => {
    signedIn({ projectRights: without("keys.all.view") });
    await inProject("/keys", ["key_web"]);
    await waitFor(() => expect(said()).toHaveLength(1));
  });
});
