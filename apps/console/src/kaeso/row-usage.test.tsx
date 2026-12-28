import { cleanup, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { signedIn, without } from "~/test/fixtures";
import { apiKey, catalogueModel, modelsApi, projectData, projectPath, usageRow } from "~/test/fixtures/project";
import { apiError, on, page, requests } from "~/test/network";
import { queryClient } from "~/query";
import { renderApp } from "~/test/render";

const USAGE = "orgs/:org/projects/:project/usage";

function windowOf(width: number) {
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: width <= Number(/max-width: (\d+)px/.exec(query)?.[1] ?? 0),
    media: query,
    addEventListener() {},
    removeEventListener() {},
    addListener() {},
    removeListener() {},
  }));
}

const answers = (key: string) =>
  on("GET", USAGE, ({ query }: { query: URLSearchParams }) =>
    page(query.get("group_by") === "day" ? [usageRow({ requests: 7 })] : [usageRow({ key, requests: 1200, cost: "4.32" })]),
  );

afterEach(() => vi.unstubAllGlobals());

describe("what a key or a model did", () => {
  it("shows a key's owner, last two weeks, requests and cost beside it in a wide window", async () => {
    windowOf(1440);
    signedIn();
    projectData({ keys: [apiKey()] });
    answers("key_web");
    await renderApp(projectPath("keys"));

    const row = await screen.findByRole("gridcell", { name: /checkout-web/ });
    await waitFor(() => expect(row).toHaveTextContent("Ada Okafor1,200$4.32"));
    expect(await screen.findByRole("img", { name: "checkout-web: requests per day, the last 14 days" })).toBeInTheDocument();
    expect(screen.getByRole("columnheader", { name: /Cost, 30 d/ })).toBeInTheDocument();
    expect(requests("GET", USAGE).map((r) => r.query.get("key"))).toContain("key_web");
  });

  it("draws a flat line beside a key nobody used, without asking for its days", async () => {
    windowOf(1440);
    signedIn();
    projectData({ keys: [apiKey()] });
    on("GET", USAGE, page([]));
    await renderApp(projectPath("keys"));

    const line = await screen.findByRole("img", { name: "checkout-web: requests per day, the last 14 days" });
    expect(line.querySelector("path")).toBeNull();
    expect(requests("GET", USAGE).map((r) => r.query.get("group_by"))).not.toContain("day");
  });

  it("writes a model's cost at the end of its row on a phone, without asking for its days", async () => {
    windowOf(390);
    signedIn();
    projectData();
    modelsApi({ models: [catalogueModel()] });
    answers("anthropic/claude-sonnet-4-5");
    await renderApp(projectPath("models"));

    expect(within(await screen.findByRole("gridcell", { name: /claude-sonnet-4-5/ })).getByText("$4.32")).toBeInTheDocument();
    expect(requests("GET", USAGE).map((r) => r.query.get("group_by"))).not.toContain("day");
  });

  it("shows only the cost between a phone and a wide window, or the requests without the right to see costs", async () => {
    windowOf(1024);
    signedIn();
    projectData({ keys: [apiKey()] });
    answers("key_web");
    const { unmount } = await renderApp(projectPath("keys"));
    expect(await screen.findByText("$4.32")).toBeInTheDocument();
    expect(screen.getByRole("columnheader", { name: /Cost, 30 d/ })).toBeInTheDocument();
    expect(screen.queryByText("1,200")).not.toBeInTheDocument();
    unmount();
    queryClient.clear();

    signedIn({ projectRights: without("costs.view") });
    await renderApp(projectPath("keys"));
    expect(await screen.findByText("1,200")).toBeInTheDocument();
    expect(screen.queryByText("$4.32")).not.toBeInTheDocument();
  });

  it("leaves a narrow window's place to a model's release when the cost can't load", async () => {
    windowOf(1024);
    signedIn();
    projectData();
    modelsApi({ models: [catalogueModel()] });
    on("GET", USAGE, () => apiError(503, "unavailable", "No usage."));
    await renderApp(projectPath("models"));
    expect(await screen.findByText("Sep 2025")).toBeInTheDocument();
    expect(screen.queryByRole("columnheader", { name: /Cost, 30 d/ })).not.toBeInTheDocument();
  });

  it("gives a model's cost the place of its release in a narrow window, unless the list is sorted by release", async () => {
    windowOf(1024);
    signedIn();
    projectData();
    modelsApi({ models: [catalogueModel()] });
    answers("anthropic/claude-sonnet-4-5");
    const { unmount } = await renderApp(projectPath("models"));
    expect(await screen.findByText("$4.32")).toBeInTheDocument();
    expect(screen.queryByText("Sep 2025")).not.toBeInTheDocument();
    unmount();
    queryClient.clear();

    await renderApp(projectPath("models?sort=release"));
    expect(await screen.findByText("Sep 2025")).toBeInTheDocument();
  });

  it("names no figures for a model line, whose requests count for the model they went to", async () => {
    signedIn();
    projectData();
    modelsApi({ models: [catalogueModel({ model_id: "claude-sonnet-latest", line_target: "claude-sonnet-4-5" })] });
    answers("anthropic/claude-sonnet-4-5");
    windowOf(1440);
    const { unmount } = await renderApp(projectPath("models"));
    const row = await screen.findByRole("gridcell", { name: /claude-sonnet-latest/ });
    await waitFor(() => expect(row).toHaveTextContent("——"));
    expect(row).not.toHaveTextContent("$0.00");
    unmount();
    queryClient.clear();

    windowOf(390);
    await renderApp(projectPath("models"));
    const phoneRow = await screen.findByRole("gridcell", { name: /claude-sonnet-latest/ });
    await waitFor(() => expect(requests("GET", USAGE).at(-1)?.query.get("group_by")).toBe("model"));
    expect(phoneRow).not.toHaveTextContent("$0.00");
    cleanup();
    queryClient.clear();

    answers("anthropic/claude-sonnet-latest");
    await renderApp(projectPath("models"));
    expect(await screen.findByText("$4.32")).toBeInTheDocument();
  });

  it("leaves the cost out without the right to see it, and everything without the right to see usage", async () => {
    windowOf(1440);
    signedIn({ projectRights: without("costs.view") });
    projectData({ keys: [apiKey()] });
    answers("key_web");
    const { unmount } = await renderApp(projectPath("keys"));
    expect(await screen.findByText("1,200")).toBeInTheDocument();
    expect(screen.queryByText("$4.32")).not.toBeInTheDocument();
    expect(screen.queryByRole("columnheader", { name: /Cost/ })).not.toBeInTheDocument();
    unmount();
    queryClient.clear();

    const before = requests("GET", USAGE).length;
    signedIn({ projectRights: without("usage.view", "costs.view") });
    await renderApp(projectPath("keys"));
    expect(await screen.findByRole("gridcell", { name: /checkout-web/ })).toBeInTheDocument();
    expect(screen.queryByRole("columnheader", { name: /Requests/ })).not.toBeInTheDocument();
    expect(requests("GET", USAGE)).toHaveLength(before);
  });

  it("leaves the line to windows wide enough for it, and asks for no key's days without requests", async () => {
    signedIn();
    projectData({ keys: [apiKey(), apiKey({ id: "key_idle", name: "idle" })] });
    answers("key_web");
    const asked = () => requests("GET", USAGE).filter((r) => r.query.get("group_by") === "day");
    const before = asked().length;
    windowOf(1280);
    const { unmount } = await renderApp(projectPath("keys"));
    expect(await screen.findByText("1,200")).toBeInTheDocument();
    expect(screen.queryByRole("columnheader", { name: /Last 14 days/ })).not.toBeInTheDocument();
    expect(asked()).toHaveLength(before);
    unmount();
    queryClient.clear();

    windowOf(1440);
    await renderApp(projectPath("keys"));
    expect(await screen.findByRole("img", { name: /^checkout-web: requests per day/ })).toBeInTheDocument();
    expect(
      asked()
        .slice(before)
        .map((r) => r.query.get("key")),
    ).toEqual(["key_web"]);
  });

  it("keeps quiet when a key's days can't load", async () => {
    windowOf(1440);
    signedIn();
    projectData({ keys: [apiKey()] });
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) =>
      query.get("group_by") === "day" ? apiError(503, "unavailable", "No days.") : page([usageRow({ key: "key_web", requests: 1200, cost: "4.32" })]),
    );
    await renderApp(projectPath("keys"));
    expect(await screen.findByText("1,200")).toBeInTheDocument();
    await waitFor(() => expect(requests("GET", USAGE).at(-1)?.query.get("group_by")).toBe("day"));
    await waitFor(() => expect(queryClient.isFetching()).toBe(0));
    expect(screen.queryByText("No days.")).not.toBeInTheDocument();
  });

  it("says on a phone when a key had no requests", async () => {
    windowOf(390);
    signedIn();
    projectData({ keys: [apiKey()] });
    answers("key_other");
    await renderApp(projectPath("keys"));
    expect(await screen.findByText("$0.00")).toBeInTheDocument();
  });

  it("holds the figures' room in a wide window until they arrive, and dims a key without any", async () => {
    windowOf(1440);
    signedIn();
    projectData({ keys: [apiKey()] });
    let arrive = () => {};
    const arrived = new Promise<void>((resolve) => (arrive = resolve));
    on("GET", USAGE, async () => {
      await arrived;
      return page([]);
    });
    await renderApp(projectPath("keys"));
    const row = await screen.findByRole("gridcell", { name: /checkout-web/ });
    expect(row).not.toHaveTextContent("$");
    arrive();
    await waitFor(() => expect(row).toHaveTextContent("0$0.00"));
  });

  it("keeps the list when usage can't load", async () => {
    windowOf(390);
    signedIn();
    projectData({ keys: [apiKey()] });
    on("GET", USAGE, apiError(400, "invalid_request", "No usage."));
    await renderApp(projectPath("keys"));
    expect(await screen.findByRole("gridcell", { name: /checkout-web/ })).toBeInTheDocument();
    expect(screen.queryByText(/in 30 days/)).not.toBeInTheDocument();
  });

  it("keeps the other columns under their headings with dashes when usage can't load in a wide window", async () => {
    windowOf(1440);
    signedIn();
    projectData({ keys: [apiKey()] });
    on("GET", USAGE, apiError(400, "invalid_request", "No usage."));
    await renderApp(projectPath("keys"));
    const row = await screen.findByRole("gridcell", { name: /checkout-web/ });
    await waitFor(() => expect(row).toHaveTextContent("Ada Okafor——"));
    expect(row).not.toHaveTextContent("$0.00");
  });
});
