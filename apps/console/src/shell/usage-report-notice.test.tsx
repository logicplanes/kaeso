import { describe, expect, it } from "vitest";
import { cleanup, screen, waitFor, within } from "@testing-library/react";
import { ORG, signedIn, whoAmI } from "~/test/fixtures";
import { usageReport } from "~/test/fixtures/instance-account";
import { notifications } from "~/test/fixtures/org";
import { on, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { act } from "@testing-library/react";
import { sessionQuery } from "~/auth/session";
import { queryClient } from "~/query";
import { showWhatsNew } from "./whats-new-request";

const PATH = `/orgs/${ORG}`;
const TITLE = "Send Kaeso an anonymous usage report?";

const release = (version: string) => ({
  version,
  published_at: "2026-10-15T12:00:00Z",
  prerelease: false,
  notes: `## Added\n\n- Everything new in ${version}.`,
  url: `https://github.com/logicplanes/kaeso/releases/tag/v${version}`,
  art: null,
});

describe("the usage report notice", () => {
  it("asks an instance admin with exactly what would be sent, and two answers of the same weight", async () => {
    signedIn({ session: whoAmI({ usage_report_notice: true }) });
    on("GET", "instance/usage-report", usageReport({ enabled: false, sending: false, notice: true, next_at: null }));
    on("PATCH", "instance/usage-report", usageReport({ enabled: false, sending: false, notice: false, next_at: null }));
    const { user } = await renderApp(PATH);
    const dialog = await screen.findByRole("dialog", { name: TITLE });
    expect(dialog).toHaveTextContent("Nothing is sent unless you agree.");
    expect(within(dialog).getByText(/^Once a day, Kaeso would tell update\.kaeso\.app which version runs here/)).toBeInTheDocument();
    expect(dialog).toHaveTextContent('"schema": 2');
    expect(dialog).not.toHaveTextContent("install");
    expect(dialog).toHaveTextContent('"requests": "1000-9999"');
    expect(within(dialog).getByText("You can change this any time under Settings › Instance › Updates.")).toBeInTheDocument();
    expect(dialog).not.toHaveTextContent(/a week|Keep it on|Turn it off/);
    expect(within(dialog).getByRole("link", { name: /What's sent/ })).toHaveAttribute("href", "https://docs.kaeso.app/self-hosting/usage-report");
    const decline = within(dialog).getByRole("button", { name: "Don't send" });
    const agree = within(dialog).getByRole("button", { name: "Send the report" });
    expect(agree.className).toBe(decline.className);
    expect(dialog, "no answer is picked, and no ring stands anywhere").toHaveFocus();
    await user.click(decline);
    await waitFor(() => expect(screen.queryByRole("dialog", { name: TITLE })).not.toBeInTheDocument());
    expect(requests("PATCH", "instance/usage-report").map((r) => r.body)).toEqual([{ enabled: false }]);
    expect(await notifications().findByText("Kaeso doesn't send the usage report")).toBeInTheDocument();
  });

  it("sends nothing until the admin agrees, and agreeing is one click", async () => {
    signedIn({ session: whoAmI({ usage_report_notice: true }) });
    on("PATCH", "instance/usage-report", usageReport({ notice: false }));
    const { user } = await renderApp(PATH);
    const dialog = await screen.findByRole("dialog", { name: TITLE });
    await user.click(within(dialog).getByRole("button", { name: "Send the report" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: TITLE })).not.toBeInTheDocument());
    expect(requests("PATCH", "instance/usage-report").map((r) => r.body)).toEqual([{ enabled: true }]);
    expect(await notifications().findByText("Kaeso sends the usage report once a day")).toBeInTheDocument();
  });

  it("closing it without a choice answers nothing, so it is asked again", async () => {
    signedIn({ session: whoAmI({ usage_report_notice: true }) });
    const { user } = await renderApp(PATH);
    await screen.findByRole("dialog", { name: TITLE });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: TITLE })).not.toBeInTheDocument());
    expect(requests("PATCH", "instance/usage-report")).toHaveLength(0);
    cleanup();
    await renderApp(PATH);
    expect(await screen.findByRole("dialog", { name: TITLE })).toBeInTheDocument();
  });

  it("asks at the next visit when the first request went through while the console was open", async () => {
    signedIn();
    await renderApp(PATH);
    await screen.findByRole("heading", { level: 1 });
    on("GET", "auth/session", whoAmI({ usage_report_notice: true }));
    await act(() => queryClient.invalidateQueries({ queryKey: sessionQuery.queryKey }));
    expect(queryClient.getQueryData(sessionQuery.queryKey)?.usage_report_notice).toBe(true);
    expect(requests("GET", "instance/usage-report")).toHaveLength(0);
    expect(screen.queryByRole("dialog", { name: TITLE })).not.toBeInTheDocument();
    cleanup();
    await renderApp(PATH);
    expect(await screen.findByRole("dialog", { name: TITLE })).toBeInTheDocument();
  });

  it("waits for What's new, so one dialog shows at a time", async () => {
    signedIn({ session: whoAmI({ usage_report_notice: true }) });
    on("GET", "me/whats-new", { current: "40.5.0", seen: "40.4.0", releases: [release("40.5.0")], running: release("40.5.0") });
    const { user } = await renderApp(PATH);
    const news = await screen.findByRole("dialog", { name: "What's new in Kaeso" });
    expect(screen.queryByRole("dialog", { name: TITLE })).not.toBeInTheDocument();
    on("GET", "me/whats-new", { current: "40.5.0", seen: "40.5.0", releases: [], running: release("40.5.0") });
    await user.click(within(news).getByRole("button", { name: "Continue" }));
    expect(await screen.findByRole("dialog", { name: TITLE })).toBeInTheDocument();
  });

  it("steps aside when someone opens What's new by hand", async () => {
    signedIn({ session: whoAmI({ usage_report_notice: true }) });
    await renderApp(PATH);
    await screen.findByRole("dialog", { name: TITLE });
    act(() => showWhatsNew());
    expect(await screen.findByRole("dialog", { name: "What's new in Kaeso" })).toBeInTheDocument();
    expect(screen.queryByRole("dialog", { name: TITLE })).not.toBeInTheDocument();
  });

  it("isn't shown when nothing is to be answered", async () => {
    signedIn();
    await renderApp(PATH);
    await screen.findByRole("heading", { level: 1 });
    expect(requests("GET", "instance/usage-report")).toHaveLength(0);
    expect(screen.queryByRole("dialog", { name: TITLE })).not.toBeInTheDocument();
  });

  it("says so when the choice can't be saved, and stays open", async () => {
    signedIn({ session: whoAmI({ usage_report_notice: true }) });
    on(
      "PATCH",
      "instance/usage-report",
      () => new Response(JSON.stringify({ error: { type: "internal", message: "Something went wrong." } }), { status: 500 }),
    );
    const { user } = await renderApp(PATH);
    const dialog = await screen.findByRole("dialog", { name: TITLE });
    await user.click(within(dialog).getByRole("button", { name: "Send the report" }));
    expect(await notifications().findByText("Your choice couldn't be saved; try again.")).toBeInTheDocument();
    expect(screen.getByRole("dialog", { name: TITLE })).toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: "Send the report" })).toBeEnabled();
  });
});
