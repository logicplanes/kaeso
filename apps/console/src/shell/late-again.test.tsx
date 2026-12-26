import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { project, signedIn } from "~/test/fixtures";
import { projectData, projectPath } from "~/test/fixtures/project";
import { logContent, logEntry, logRow, logsData } from "~/test/fixtures/project-logs";
import { listed } from "~/test/fixtures/project";
import { on } from "~/test/network";
import { renderApp } from "~/test/render";
import { toast } from "./toast";

// Each part's file is gone at first, and can be had again once the server is back, when `arrives` lets it through.
const server = vi.hoisted(() => ({ gone: true, arrives: Promise.resolve() }));
const lost = vi.hoisted(() => async (original: () => Promise<object>) => {
  if (server.gone) throw new TypeError("Failed to fetch dynamically imported module");
  await server.arrives;
  return original();
});
vi.mock("~/features/project/logs/conversation", lost);
vi.mock("~/features/project/prompts/prompts-page", lost);
vi.mock("~/kaeso/allowed-networks", lost);

const TITLE = "Part of the console couldn't load";

describe("a part that was missing and can be had again", () => {
  beforeEach(() => {
    server.gone = true;
    server.arrives = Promise.resolve();
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project", project());
    on("GET", "orgs/:org/projects/:project/prompts", listed([]));
  });

  it("comes beside the settings while someone goes on typing in one of them", async () => {
    let arrive = () => {};
    const { user } = await renderApp(projectPath("settings"));
    const missing = await screen.findByText(TITLE);
    const again = () => within(missing.closest("[role=alert]") as HTMLElement).getByRole("button", { name: "Try again" });
    const name = screen.getByRole("textbox", { name: "Project name" });
    await user.type(name, ", new");
    server.gone = false;
    server.arrives = new Promise((resolve) => (arrive = resolve));
    fireEvent(window, new Event("online"));
    await waitFor(() => expect(again()).toHaveAttribute("aria-busy", "true"));
    expect(name).toBeVisible();
    expect(name).toHaveFocus();
    await act(async () => arrive());
    expect(await screen.findByRole("button", { name: "Edit allowed networks" })).toBeInTheDocument();
    expect(screen.queryByText(TITLE)).not.toBeInTheDocument();
    expect(name).toHaveFocus();
    expect(name).toHaveValue("Checkout assistant, new");
  });

  it("comes with another try where it is an open request's conversation", async () => {
    logsData({
      rows: [logRow()],
      entries: [logEntry({ content: logContent({ model: "gpt-5.4-mini", messages: [{ role: "user", content: "Where is order 7?" }] }, {}) })],
    });
    const { user } = await renderApp(projectPath("logs?log=req_0001"));
    const sheet = await screen.findByRole("dialog", { name: /^\d{3}/ });
    await user.click(await within(sheet).findByRole("tab", { name: "Request" }));
    expect(await within(sheet).findByText(TITLE)).toBeInTheDocument();
    server.gone = false;
    await user.click(within(sheet).getByRole("button", { name: "Try again" }));
    expect(await within(sheet).findByText("Where is order 7?")).toBeInTheDocument();
    expect(within(sheet).queryByText(TITLE)).not.toBeInTheDocument();
  });

  // Last, since a page's code stays once it is in.
  it("comes where it is a whole page, with another try or on the next visit, and isn't called an unexpected error", async () => {
    const failed = vi.spyOn(toast, "error");
    const { user, router } = await renderApp(projectPath("prompts"));
    await user.click(await screen.findByRole("button", { name: "Try again" }));
    expect(await screen.findByText(TITLE)).toBeInTheDocument();
    expect(screen.getByRole("navigation", { name: "Console" })).toBeInTheDocument();
    expect(failed).not.toHaveBeenCalled();
    await act(() => router.navigate({ to: projectPath("settings") }));
    await screen.findByRole("textbox", { name: "Project name" });
    await new Promise((resolve) => setTimeout(resolve, 1_100));
    server.gone = false;
    await act(() => router.navigate({ to: projectPath("prompts") }));
    expect(await screen.findByRole("heading", { level: 1, name: "Prompts" }, { timeout: 5_000 })).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByText(TITLE)).not.toBeInTheDocument());
    expect(screen.queryByRole("heading", { name: "Couldn't load this page" })).not.toBeInTheDocument();
    failed.mockRestore();
  });
});
