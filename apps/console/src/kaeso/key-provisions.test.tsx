import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { signedIn, without } from "~/test/fixtures";
import { paged } from "~/test/fixtures/org";
import { keyProvision, projectData, projectMember, projectPath } from "~/test/fixtures/project";
import { createdKey } from "~/test/fixtures/shell";
import { on, requests } from "~/test/network";
import { renderApp } from "~/test/render";

const CLAIM = "orgs/:org/projects/:project/key-provisions/:provision/claim";
const mine = keyProvision({
  id: "kprov_mine",
  name: "ada-laptop",
  user: { id: "usr_ada", name: "Ada Okafor" },
  provisioned_by: { id: "usr_lin", name: "Lin Wei" },
});

describe("provisioned keys", () => {
  it("lets the member claim a waiting key from the account page and shows its secret once", async () => {
    signedIn();
    on("GET", "me/keys", paged([]));
    on("GET", "me/key-provisions", paged([mine, keyProvision({ id: "kprov_done", name: "old-laptop", state: "claimed" })]));
    on("POST", CLAIM, createdKey({ name: "ada-laptop" }));
    const { user } = await renderApp("/settings/account/keys");

    const waiting = await screen.findByRole("grid", { name: "Keys waiting for you" });
    expect(within(waiting).queryByRole("gridcell", { name: /old-laptop/ })).not.toBeInTheDocument();
    expect(within(waiting).getByRole("gridcell", { name: /ada-laptop/ })).toHaveTextContent("From Lin Wei in Checkout assistant");
    await user.click(within(waiting).getByRole("button", { name: "Claim key" }));
    const dialog = await screen.findByRole("dialog", { name: "Claim ada-laptop" });
    expect(within(dialog).getByText("Lin Wei set this key up for you; claiming creates it and shows its secret once.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Claim ada-laptop" })).not.toBeInTheDocument());
    await user.click(within(waiting).getByRole("button", { name: "Claim key" }));
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Claim ada-laptop" })).not.toBeInTheDocument());
    expect(requests("POST", CLAIM)).toEqual([]);
    await user.click(within(waiting).getByRole("button", { name: "Claim key" }));
    await user.click(within(await screen.findByRole("dialog", { name: "Claim ada-laptop" })).getByRole("button", { name: "Claim key" }));

    const reveal = await screen.findByRole("dialog", { name: "Key claimed" });
    expect(within(reveal).getByText("Copy the key now: it's shown once, and Kaeso keeps only a hash of it.")).toBeInTheDocument();
    expect(within(reveal).getAllByText(createdKey().secret).length).toBeGreaterThan(0);
    expect(requests("POST", CLAIM).map((r) => r.params.provision)).toEqual(["kprov_mine"]);
    await user.keyboard("{Escape}");
    expect(await screen.findByRole("button", { name: "Close without copying" })).toBeInTheDocument();
  });

  it("keeps the dialog open while the key is being made, so its secret is never lost", async () => {
    signedIn();
    on("GET", "me/keys", paged([]));
    on("GET", "me/key-provisions", paged([mine]));
    let respond: (value: unknown) => void = () => undefined;
    on("POST", CLAIM, () => new Promise((resolve) => (respond = resolve)));
    const { user } = await renderApp("/settings/account/keys");

    await user.click(await screen.findByRole("button", { name: "Claim key" }));
    const dialog = await screen.findByRole("dialog", { name: "Claim ada-laptop" });
    await user.click(within(dialog).getByRole("button", { name: "Claim key" }));
    await waitFor(() => expect(within(dialog).getByRole("button", { name: "Cancel" })).toBeDisabled());
    await user.keyboard("{Escape}");
    expect(dialog).toBeInTheDocument();
    respond(createdKey({ name: "ada-laptop" }));
    expect(await screen.findByRole("dialog", { name: "Key claimed" })).toBeInTheDocument();
  });

  it("shows nothing on the account page when no key waits", async () => {
    signedIn();
    on("GET", "me/keys", paged([]));
    on("GET", "me/key-provisions", paged([]));
    await renderApp("/settings/account/keys");
    await waitFor(() => expect(requests("GET", "me/key-provisions")).toHaveLength(1));
    expect(screen.queryByRole("grid", { name: "Keys waiting for you" })).not.toBeInTheDocument();
  });

  it("lists every provisioned key of the project with its state, and the member's own waiting key apart", async () => {
    signedIn();
    projectData();
    on("GET", "me/key-provisions", paged([mine]));
    on(
      "GET",
      "orgs/:org/projects/:project/key-provisions",
      paged([
        mine,
        keyProvision(),
        keyProvision({ id: "kprov_c", name: "claimed-one", state: "claimed" }),
        keyProvision({ id: "kprov_r", name: "revoked-one", state: "revoked" }),
        keyProvision({ id: "kprov_e", name: "expired-one", state: "expired" }),
      ]),
    );
    await renderApp(projectPath("keys"));

    const own = await screen.findByRole("grid", { name: "Keys waiting for you" });
    expect(within(own).getByRole("gridcell", { name: /ada-laptop/ })).toHaveTextContent("From Lin Wei");
    const all = await screen.findByRole("grid", { name: "Provisioned keys" });
    expect(within(all).queryByRole("gridcell", { name: /ada-laptop/ })).not.toBeInTheDocument();
    expect(within(all).getByRole("gridcell", { name: /grace-laptop/ })).toHaveTextContent(/Waits until/);
    expect(within(all).getByRole("gridcell", { name: /claimed-one/ })).toHaveTextContent("Claimed");
    expect(within(all).getByRole("gridcell", { name: /revoked-one/ })).toHaveTextContent("Revoked");
    expect(within(all).getByRole("gridcell", { name: /expired-one/ })).toHaveTextContent("Expired");
    expect(within(all).getAllByRole("button", { name: "Revoke" })).toHaveLength(1);
    expect(requests("GET", "orgs/:org/projects/:project/key-provisions").map((r) => r.query.get("include_closed"))).toEqual(["true"]);
  });

  it("marks only the key being revoked as busy", async () => {
    signedIn();
    projectData();
    on("GET", "me/key-provisions", paged([]));
    on("GET", "orgs/:org/projects/:project/key-provisions", paged([keyProvision(), keyProvision({ id: "kprov_b", name: "grace-phone" })]));
    let respond: (value: unknown) => void = () => undefined;
    on("POST", "orgs/:org/projects/:project/key-provisions/:provision/revoke", () => new Promise((resolve) => (respond = resolve)));
    const { user } = await renderApp(projectPath("keys"));

    const all = await screen.findByRole("grid", { name: "Provisioned keys" });
    const [first, second] = within(all).getAllByRole("button", { name: "Revoke" }) as [HTMLElement, HTMLElement];
    await user.click(first);
    await waitFor(() => expect(first).toHaveAttribute("aria-busy", "true"));
    expect(second).not.toHaveAttribute("aria-busy");
    respond(keyProvision({ state: "revoked" }));
    await waitFor(() => expect(requests("POST", "orgs/:org/projects/:project/key-provisions/:provision/revoke")).toHaveLength(1));
  });

  it("reads every page of the waiting and the provisioned keys", async () => {
    signedIn();
    projectData();
    on("GET", "me/key-provisions", ({ query }: { query: URLSearchParams }) =>
      query.get("after") ? paged([keyProvision({ ...mine, id: "kprov_two", name: "ada-phone" })]) : paged([mine], "kprov_mine"),
    );
    on("GET", "orgs/:org/projects/:project/key-provisions", ({ query }: { query: URLSearchParams }) =>
      query.get("after") ? paged([keyProvision({ id: "kprov_b", name: "second-page" })]) : paged([keyProvision()], "kprov_grace"),
    );
    await renderApp(projectPath("keys"));

    const own = await screen.findByRole("grid", { name: "Keys waiting for you" });
    expect(await within(own).findByRole("gridcell", { name: /ada-phone/ })).toBeInTheDocument();
    expect(within(own).getByRole("gridcell", { name: /ada-laptop/ })).toBeInTheDocument();
    const all = await screen.findByRole("grid", { name: "Provisioned keys" });
    expect(within(all).getByRole("gridcell", { name: /second-page/ })).toBeInTheDocument();
    expect(requests("GET", "orgs/:org/projects/:project/key-provisions").map((r) => r.query.get("after"))).toEqual([null, "kprov_grace"]);
  });

  it("asks for no provisioned keys in a member's sheet from someone who can't see every key", async () => {
    signedIn({ projectRights: without("keys.all.view", "keys.all.manage", "keys.all.create") });
    projectData({ members: [projectMember()] });
    on("GET", "orgs/:org/projects/:project/members/:user", projectMember());
    await renderApp(projectPath("members?member=usr_grace"));
    await within(await screen.findByRole("dialog", { name: "Grace Hopper" })).findByText("Joined");
    expect(requests("GET", "orgs/:org/projects/:project/key-provisions")).toEqual([]);
    expect(screen.queryByRole("grid", { name: "Provisioned keys" })).not.toBeInTheDocument();
  });
});
