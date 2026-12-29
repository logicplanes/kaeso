import { screen, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { ORG, providers, signedIn } from "~/test/fixtures";
import { credential, paged } from "~/test/fixtures/org";
import { usageSplit } from "~/test/fixtures/split";
import { on, page, requests } from "~/test/network";
import { renderApp } from "~/test/render";

describe("the organization analytics address", () => {
  const asked = () => requests("GET", "orgs/:org/usage/split").map((r) => Object.fromEntries(r.query));

  it("falls back to projects and the last 30 days for values it doesn't know, and reads a custom range", async () => {
    signedIn();
    on("GET", "orgs/:org/usage/split", usageSplit([]));
    const { router } = await renderApp(`/orgs/${ORG}/analytics?metric=planets&period=bogus`);
    await waitFor(() => expect(asked()[0]).toMatchObject({ by: "project", top_by: "cost" }));
    expect(screen.getAllByText("Last 30 days").length).toBeGreaterThan(0);
    await router.navigate({ to: "/orgs/$org/analytics/$view", params: { org: ORG, view: "members" }, search: { from: "2026-10-01", to: "2026-10-07" } });
    await waitFor(() => expect(asked().at(-1)).toMatchObject({ by: "member", from: "2026-10-01", to: "2026-10-07" }));
  });
});

describe("the organization's projects and providers", () => {
  it("opens the create dialog from the address", async () => {
    signedIn();
    await renderApp(`/orgs/${ORG}/projects?create=true`);
    expect(await screen.findByRole("dialog", { name: "Create project" })).toBeInTheDocument();
  });

  it("lists the projects without a dialog otherwise", async () => {
    signedIn();
    await renderApp(`/orgs/${ORG}/projects?create=soon`);
    expect(await screen.findByRole("heading", { name: "Projects", level: 1 })).toBeInTheDocument();
    expect(screen.queryByRole("dialog", { name: "Create project" })).not.toBeInTheDocument();
  });

  it("shows the provider keys", async () => {
    signedIn();
    on("GET", "orgs/:org/credentials", { data: [credential()] });
    on("GET", "orgs/:org/members", paged([]));
    on("GET", "orgs/:org/platform-keys", paged([]));
    await renderApp(`/orgs/${ORG}/providers`);
    expect(await screen.findByRole("heading", { name: "Providers", level: 1 })).toBeInTheDocument();
    expect(await screen.findByText("OpenAI production")).toBeInTheDocument();
  });

  it("names every provider by its own name from the first frame, waiting for the list of providers", async () => {
    signedIn();
    let answer: (value: unknown) => void = () => undefined;
    on("GET", "orgs/:org/providers", () => new Promise((resolve) => (answer = resolve)));
    on("GET", "orgs/:org/credentials", { data: [credential({ provider: "xai", name: "Grok main" })] });
    on("GET", "orgs/:org/members", paged([]));
    on("GET", "orgs/:org/platform-keys", paged([]));
    const rendered = renderApp(`/orgs/${ORG}/providers`);
    await waitFor(() => expect(requests("GET", "orgs/:org/providers")).toHaveLength(1));
    expect(screen.queryByText("Grok main")).not.toBeInTheDocument();
    expect(screen.queryByText("Xai")).not.toBeInTheDocument();
    answer(page(providers));
    await rendered;
    expect(await screen.findByText("Grok main")).toBeInTheDocument();
    expect(screen.getAllByText("SpaceX").length).toBeGreaterThan(0);
    expect(screen.queryByText("Xai")).not.toBeInTheDocument();
  });

  it("opens the organization when the list of providers can't load", async () => {
    signedIn();
    on("GET", "orgs/:org/providers", () => {
      throw new TypeError("Failed to fetch");
    });
    await renderApp(`/orgs/${ORG}/projects`);
    expect(await screen.findByRole("heading", { name: "Projects", level: 1 })).toBeInTheDocument();
  });
});
