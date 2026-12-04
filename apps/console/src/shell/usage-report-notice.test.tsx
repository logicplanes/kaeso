import { describe, expect, it } from "vitest";
import { screen, waitFor, within } from "@testing-library/react";
import { ORG, signedIn, whoAmI } from "~/test/fixtures";
import { usageReport } from "~/test/fixtures/instance-account";
import { notifications } from "~/test/fixtures/org";
import { on, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { act } from "@testing-library/react";
import { showWhatsNew } from "./whats-new-request";

const PATH = `/orgs/${ORG}`;
const TITLE = "Kaeso now sends an anonymous usage report";

const release = (version: string) => ({
  version,
  published_at: "2026-10-15T12:00:00Z",
  prerelease: false,
  notes: `## Added\n\n- Everything new in ${version}.`,
  url: `https://github.com/logicplanes/kaeso/releases/tag/v${version}`,
  art: null,
});

describe("the usage report notice", () => {
  it("shows an instance admin exactly what is sent, and turning it off answers it", async () => {
    signedIn({ session: whoAmI({ usage_report_notice: true }) });
    on("GET", "instance/usage-report", usageReport({ notice: true }));
    on("PATCH", "instance/usage-report", usageReport({ enabled: false, sending: false, notice: false, next_at: null }));
    const { user } = await renderApp(PATH);
    const dialog = await screen.findByRole("dialog", { name: TITLE });
    expect(within(dialog).getByText(/Once a day, Kaeso tells update\.kaeso\.app which version runs here/)).toBeInTheDocument();
    expect(dialog).toHaveTextContent('"install_id": "5f0c9a1e5b7d4c2a8e6f1b0d9c7a5e3f"');
    expect(dialog).toHaveTextContent('"requests": "1000-9999"');
    expect(within(dialog).getByText(/Until you choose, nothing goes out for a week/)).toBeInTheDocument();
    expect(within(dialog).getByRole("link", { name: /What's sent/ })).toHaveAttribute("href", "https://docs.kaeso.app/self-hosting/usage-report");
    await user.click(within(dialog).getByRole("button", { name: "Turn it off" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: TITLE })).not.toBeInTheDocument());
    expect(requests("PATCH", "instance/usage-report").map((r) => r.body)).toEqual([{ enabled: false }]);
  });

  it("keeps it on when the admin says so", async () => {
    signedIn({ session: whoAmI({ usage_report_notice: true }) });
    on("PATCH", "instance/usage-report", usageReport({ notice: false }));
    const { user } = await renderApp(PATH);
    const dialog = await screen.findByRole("dialog", { name: TITLE });
    await user.click(within(dialog).getByRole("button", { name: "Keep it on" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: TITLE })).not.toBeInTheDocument());
    expect(requests("PATCH", "instance/usage-report").map((r) => r.body)).toEqual([{ enabled: true }]);
  });

  it("closing it without a choice changes nothing", async () => {
    signedIn({ session: whoAmI({ usage_report_notice: true }) });
    const { user } = await renderApp(PATH);
    await screen.findByRole("dialog", { name: TITLE });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: TITLE })).not.toBeInTheDocument());
    expect(requests("PATCH", "instance/usage-report")).toHaveLength(0);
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
    await user.click(within(dialog).getByRole("button", { name: "Keep it on" }));
    expect(await notifications().findByText("Your choice couldn't be saved; try again.")).toBeInTheDocument();
    expect(screen.getByRole("dialog", { name: TITLE })).toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: "Keep it on" })).toBeEnabled();
  });
});
