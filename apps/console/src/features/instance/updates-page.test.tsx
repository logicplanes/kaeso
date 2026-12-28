import { describe, expect, it, vi } from "vitest";
import { screen, waitFor, within } from "@testing-library/react";
import { signedIn } from "~/test/fixtures";
import { available, release, updateJob, updateSettings, updates, usageReport } from "~/test/fixtures/instance-account";
import { fill, hoverReason, notifications } from "~/test/fixtures/org";
import { signedInReply } from "~/test/fixtures/public";
import { apiError, on, page, requests } from "~/test/network";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";
import type { UpdatesView } from "~/api/generated/types";

const PATH = "/settings/instance/updates";

async function choose(user: Awaited<ReturnType<typeof renderApp>>["user"], select: string, option: string) {
  await user.click(screen.getByRole("combobox", { name: select }));
  await user.click(await screen.findByRole("option", { name: new RegExp(`^${option}`) }));
}

function history(jobs: ReturnType<typeof updateJob>[] = []) {
  on("GET", "instance/updates/jobs", page(jobs));
}

describe("instance updates page", () => {
  it("loads older updates on request", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    on("GET", "instance/updates/jobs", ({ query }: { query: URLSearchParams }) =>
      query.get("after") === "cur_2"
        ? page([
            updateJob({
              id: "upd_01k7a3f8m2xq4v9c5r6t8w0yz3",
              from: "40.4.0",
              to: "40.4.1",
              state: "succeeded",
              step: "online",
              finished_at: "2026-09-01T12:01:00Z",
            }),
          ])
        : page([updateJob({ state: "succeeded", step: "online", finished_at: "2026-10-15T12:01:00Z" })], "cur_2"),
    );
    const { user } = await renderApp(PATH);
    const table = await screen.findByRole("table", { name: "History" });
    expect(await within(table).findByText("40.4.2 to 40.4.3")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Load more" }));
    expect(await within(table).findByText("40.4.0 to 40.4.1")).toBeInTheDocument();
  });

  it("on a phone, says in one row of the history which versions, when, by whom and how it ended", async () => {
    asPhone();
    signedIn();
    on("GET", "instance/updates", updates());
    history([updateJob({ from: "40.4.2", to: "40.4.3", state: "succeeded", step: "online", automatic: true, finished_at: "2026-10-15T12:01:00Z" })]);
    await renderApp(PATH);
    const cells = within(await screen.findByRole("row", { name: /40\.4\.2 to 40\.4\.3/ })).getAllByRole("cell");
    expect(cells).toHaveLength(2);
    expect(cells[0]).toHaveTextContent(/^40\.4\.2 to 40\.4\.3\s*15 Oct 2026.* · Automatically$/);
    expect(cells[1]).toHaveTextContent("Updated");
  });

  it("sets versions in the history as written, and a pre-release's badges too", async () => {
    signedIn();
    on(
      "GET",
      "instance/updates",
      available({
        latest: release({ version: "40.4.4-rc.1", prerelease: true }),
        releases: [release({ version: "40.4.4-rc.1", prerelease: true })],
        can_apply: false,
      }),
    );
    history([updateJob({ from: "40.4.2", to: "40.4.3-rc.1", state: "succeeded", step: "online", finished_at: "2026-10-15T12:01:00Z" })]);
    await renderApp(PATH);
    const table = await screen.findByRole("table", { name: "History" });
    expect(await within(table).findByText("40.4.2 to 40.4.3-rc.1")).not.toHaveClass("tabular");
    expect(within(table).getByText(/^15 Oct 2026/)).toHaveClass("tabular");
    expect(await screen.findByText("40.4.4-rc.1 available")).not.toHaveClass("tabular");
    expect(screen.getAllByText("Pre-release")[0]).not.toHaveClass("tabular");
  });

  it("says the install is up to date, without a time of the last check, and looks again on Check now", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    on("POST", "instance/updates/check", updates());
    history();
    const { user } = await renderApp(PATH);
    expect(await screen.findByRole("heading", { name: "Updates", level: 1 })).toBeInTheDocument();
    expect(await screen.findByText("Up to date")).toBeInTheDocument();
    expect(screen.getByText("Kaeso 40.4.2")).toBeInTheDocument();
    expect(screen.queryByText(/Checked|twice a day|Not checked/)).not.toBeInTheDocument();
    expect(await screen.findByText("No updates yet")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Update now" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Check now" }));
    expect(await notifications().findByText("Kaeso is up to date")).toBeInTheDocument();
    expect(requests("POST", "instance/updates/check")).toHaveLength(1);
  });

  it("says what Check now found, and when the check failed", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    history();
    let failing = false;
    on("POST", "instance/updates/check", () =>
      failing
        ? updates({ check: { last_checked_at: "2026-10-15T12:00:00Z", last_success_at: null, next_check_at: null, error: "release server unreachable" } })
        : available(),
    );
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Check now" }));
    expect(await notifications().findByText("Kaeso 40.4.3 is out")).toBeInTheDocument();
    failing = true;
    await user.click(screen.getByRole("button", { name: "Check now" }));
    expect(await notifications().findByText("The last release check failed; Kaeso tries again shortly.")).toBeInTheDocument();
  });

  it("shows a new release with its notes, installing by itself in the next update window unless you update now", async () => {
    signedIn();
    on("GET", "instance/updates", available());
    history();
    await renderApp(PATH);
    const next = await screen.findByText("40.4.3 installs next");
    expect(next.parentElement, "on a phone, the status moves under What's new instead of past the edge").toHaveClass("flex-wrap");
    expect(screen.getByText("Next update window 16 Oct 2026, 03:00.")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Kaeso 40.4.3" })).toBeInTheDocument();
    const notes = screen.getByRole("region", { name: "Release notes of 40.4.3" });
    expect(within(notes).getByText("Streams keep their last chunk when a provider closes early.")).toBeInTheDocument();
    expect(within(notes).queryByText("40.4.3"), "the section's title already names the one release").not.toBeInTheDocument();
    const header = screen.getByRole("heading", { name: "Kaeso 40.4.3" }).closest("header") as HTMLElement;
    expect(within(header).getByRole("link", { name: /On GitHub/ })).toHaveAttribute("href", "https://github.com/logicplanes/kaeso/releases/tag/v40.4.3");
    expect(screen.getByRole("button", { name: "Update now" })).not.toHaveClass("material-primary");
    expect(screen.queryByText(/install\.sh/)).not.toBeInTheDocument();
    expect(requests("POST", "instance/updates/apply")).toHaveLength(0);
  });

  it("updates now after a confirmation that shows the release and its notes, and follows each step", async () => {
    signedIn();
    on("GET", "instance/updates", available());
    history();
    let polls = 0;
    on("POST", "instance/updates/apply", () => updateJob());
    on("GET", "instance/updates/jobs/:update", () => {
      polls += 1;
      return polls < 2 ? updateJob({ step: "migrating" }) : updateJob({ state: "succeeded", step: "online", finished_at: "2026-10-15T12:01:00Z" });
    });
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Update now" }));
    const confirm = await screen.findByRole("dialog", { name: "Update to Kaeso 40.4.3?" });
    const notes = within(confirm).getByRole("region", { name: "Release notes of 40.4.3" });
    expect(within(notes).getByText("Streams keep their last chunk when a provider closes early.")).toBeInTheDocument();
    expect(within(confirm).getByText(/Back up PostgreSQL and ClickHouse first/)).toBeInTheDocument();
    expect(within(confirm).getByText(/signed by Kaeso's release workflow/)).toBeInTheDocument();
    expect(within(confirm).getByText("When your last sign-in isn't recent, Kaeso asks you to sign in again first.")).toBeInTheDocument();
    await user.click(within(confirm).getByRole("button", { name: "Update now" }));
    await waitFor(() => expect(requests("POST", "instance/updates/apply").at(-1)?.body).toEqual({ version: "40.4.3" }));

    const progress = await screen.findByRole("dialog", { name: "Updating to Kaeso 40.4.3" });
    const steps = within(progress).getByRole("group", { name: "Steps" });
    await waitFor(() => expect(within(steps).getAllByText("Done")).toHaveLength(3));
    expect(within(steps).getByText("In progress")).toBeInTheDocument();
    expect(within(steps).getByText("Waiting")).toBeInTheDocument();
    expect(await screen.findByRole("dialog", { name: "Kaeso 40.4.3 is running" }, { timeout: 5_000 })).toBeInTheDocument();
    const reload = vi.spyOn(window.location, "reload").mockImplementation(() => undefined);
    await user.click(screen.getByRole("button", { name: "Reload the console" }));
    expect(reload).toHaveBeenCalledOnce();
    reload.mockRestore();
  });

  it("asks for a fresh sign-in before it updates now, then updates", async () => {
    signedIn();
    on("GET", "instance/updates", available({ settings: updateSettings({ mode: "manual", next_auto_update_at: null }) }));
    history();
    on("GET", "me/sign-in-again", { password: true, magic_link: false, sso: [] });
    on("POST", "auth/password", signedInReply());
    let asked = false;
    on("POST", "instance/updates/apply", () => {
      if (asked) return updateJob();
      asked = true;
      return apiError(403, "recent_sign_in_required", "Sign in again to do this.");
    });
    on("GET", "instance/updates/jobs/:update", () => updateJob({ step: "downloading" }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Update now" }));
    await user.click(within(await screen.findByRole("dialog", { name: "Update to Kaeso 40.4.3?" })).getByRole("button", { name: "Update now" }));
    const again = await screen.findByRole("dialog", { name: "Sign in again to continue" });
    await fill(user, await within(again).findByLabelText("Password"), "correct horse battery");
    await user.click(within(again).getByRole("button", { name: "Sign in" }));
    expect(await screen.findByRole("dialog", { name: "Updating to Kaeso 40.4.3" })).toBeInTheDocument();
    expect(requests("POST", "instance/updates/apply")).toHaveLength(2);
    expect(screen.queryByText(/Sign in again to do this/)).not.toBeInTheDocument();
  });

  it("offers the newer release when the one confirmed is no longer the newest", async () => {
    signedIn();
    let newer = false;
    on("GET", "instance/updates", () => {
      const r = release(newer ? { version: "40.4.4", url: "https://github.com/logicplanes/kaeso/releases/tag/v40.4.4" } : {});
      return available({ latest: r, releases: [r] });
    });
    history();
    on("POST", "instance/updates/apply", () => {
      newer = true;
      return apiError(422, "invalid_request", "A newer release is offered now; update to that one.", { param: "version" });
    });
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Update now" }));
    await user.click(within(await screen.findByRole("dialog", { name: "Update to Kaeso 40.4.3?" })).getByRole("button", { name: "Update now" }));
    expect(await notifications().findByText("A newer release is offered now; update to that one.")).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(await screen.findByText("40.4.4 installs next")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Update now" }));
    expect(await screen.findByRole("dialog", { name: "Update to Kaeso 40.4.4?" })).toBeInTheDocument();
  });

  it("cancels a confirmation, and sends it with the keyboard", async () => {
    signedIn();
    on("GET", "instance/updates", available());
    history();
    on("POST", "instance/updates/apply", () => updateJob());
    on("GET", "instance/updates/jobs/:update", () => updateJob({ step: "verifying" }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Update now" }));
    await user.click(within(await screen.findByRole("dialog")).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(requests("POST", "instance/updates/apply")).toHaveLength(0);
    await user.click(screen.getByRole("button", { name: "Update now" }));
    await screen.findByRole("dialog", { name: "Update to Kaeso 40.4.3?" });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await user.click(screen.getByRole("button", { name: "Update now" }));
    await screen.findByRole("dialog", { name: "Update to Kaeso 40.4.3?" });
    await user.keyboard("{Control>}{Enter}{/Control}");
    await waitFor(() => expect(requests("POST", "instance/updates/apply")).toHaveLength(1));
    expect(await screen.findByRole("dialog", { name: "Updating to Kaeso 40.4.3" })).toBeInTheDocument();
  });

  it("shows a running update's progress, and how it ended", async () => {
    signedIn();
    on("GET", "instance/updates", available({ job: updateJob(), can_apply: false }));
    history();
    on(
      "GET",
      "instance/updates/jobs/:update",
      updateJob({
        state: "rolled_back",
        step: "migrating",
        reason: "unhealthy",
        detail: "the new gateway reported itself unhealthy",
        finished_at: "2026-10-15T12:02:00Z",
      }),
    );
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("Updating to Kaeso 40.4.3")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Show progress" }));
    const dialog = await screen.findByRole("dialog");
    expect(await within(dialog).findByText("The new version didn't start.")).toBeInTheDocument();
    expect(within(dialog).getByText(/^Kaeso 40\.4\.2 runs again, unchanged\./)).toBeInTheDocument();
    expect(within(dialog).getByText("the new gateway reported itself unhealthy")).toBeInTheDocument();
    expect(within(dialog).getByText("Stopped")).toBeInTheDocument();
    await user.click(within(dialog).getAllByRole("button", { name: "Close" }).at(-1) as HTMLElement);
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("says when Kaeso is away during the switch and when the previous version doesn't come back", async () => {
    signedIn();
    on("GET", "instance/updates", available({ job: updateJob(), can_apply: false }));
    history();
    let calls = 0;
    on("GET", "instance/updates/jobs/:update", () => {
      calls += 1;
      return calls === 1
        ? apiError(503, "unavailable", "Kaeso is being updated; try again in a minute.")
        : updateJob({ state: "rollback_failed", step: "migrating", finished_at: "2026-10-15T12:02:00Z" });
    });
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Show progress" }));
    expect(await screen.findByText("Kaeso is switching over; this window reconnects by itself.")).toBeInTheDocument();
    expect(await screen.findByText("The update didn't finish.", {}, { timeout: 5_000 })).toBeInTheDocument();
  });

  it("with manual updates, leaves each release to an admin, with Update now and no update window", async () => {
    signedIn();
    on("GET", "instance/updates", available({ settings: updateSettings({ mode: "manual", next_auto_update_at: null }) }));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("Kaeso 40.4.3 waits for you to install it.")).toBeInTheDocument();
    expect(screen.getByText("40.4.3 available")).toBeInTheDocument();
    expect(screen.queryByText("40.4.3 installs next")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Update now" })).toHaveClass("material-primary");
    expect(screen.getByRole("combobox", { name: "How updates install" })).toHaveTextContent("Manually");
    expect(screen.getByText("You start each update on this page once one is out.")).toBeInTheDocument();
    expect(screen.queryByText("Update window")).not.toBeInTheDocument();
    expect(screen.queryByText(/install\.sh/), "the updater installs it, so no command by hand").not.toBeInTheDocument();
    const nav = await screen.findByRole("navigation", { name: "Settings" }).catch(() => screen.findByRole("complementary", { name: "Settings" }));
    const link = await within(nav).findByRole("link", { name: /Updates/ });
    await waitFor(() => expect(within(link).getByText("New")).toBeInTheDocument());
  });

  it("with manual updates, says when the install last updated", async () => {
    signedIn();
    on("GET", "instance/updates", updates({ settings: updateSettings({ mode: "manual", next_auto_update_at: null }), updated_at: "2026-10-15T03:04:00Z" }));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("Updated 15 Oct 2026; you install each release.")).toBeInTheDocument();
    expect(screen.getByText("Up to date")).toBeInTheDocument();
    expect(screen.queryByText(/update window/i)).not.toBeInTheDocument();
  });

  it("with manual updates and no update yet, says releases install from this page", async () => {
    signedIn();
    on("GET", "instance/updates", updates({ settings: updateSettings({ mode: "manual", next_auto_update_at: null }) }));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("You install each new release from this page.")).toBeInTheDocument();
  });

  it("switches between automatic and manual updates and says what changed", async () => {
    signedIn();
    let current = updateSettings();
    on("GET", "instance/updates", () => updates({ settings: current }));
    history();
    on("PATCH", "instance/updates/settings", ({ body }: { body: Partial<UpdatesView["settings"]> }) => {
      current = { ...current, ...body, next_auto_update_at: body.mode === "manual" ? null : "2026-10-16T03:00:00Z" };
      return updates({ settings: current });
    });
    const { user } = await renderApp(PATH);
    const mode = await screen.findByRole("combobox", { name: "How updates install" });
    expect(mode).toHaveTextContent("Automatically");
    expect(screen.getByText("In the update window; major versions wait for you.")).toBeInTheDocument();
    await choose(user, "How updates install", "Manually");
    expect(await notifications().findByText("You now install each update yourself")).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByText("Update window")).not.toBeInTheDocument());
    expect(screen.queryByText(/Next update window/)).not.toBeInTheDocument();
    await choose(user, "How updates install", "Automatically");
    expect(await notifications().findByText("Updates now install automatically")).toBeInTheDocument();
    expect(await screen.findByText("Update window")).toBeInTheDocument();
    expect(await screen.findByText("Next update window 16 Oct 2026, 03:00.")).toBeInTheDocument();
    expect(requests("PATCH", "instance/updates/settings").map((r) => r.body)).toEqual([{ mode: "manual" }, { mode: "automatic" }]);
  });

  it("needs the updater before updates can install automatically again", async () => {
    signedIn();
    on(
      "GET",
      "instance/updates",
      updates({ settings: updateSettings({ mode: "manual", next_auto_update_at: null }), updater: { state: "not_installed", version: null } }),
    );
    history();
    const { user } = await renderApp(PATH);
    const mode = await screen.findByRole("combobox", { name: "How updates install" });
    expect(mode).toHaveTextContent("Manually");
    await user.click(mode);
    expect(await screen.findByRole("option", { name: /Automatically/ })).toHaveAttribute("aria-disabled", "true");
  });

  it("says when the updater last updated the install, while it updates and once it's done", async () => {
    signedIn();
    on("GET", "instance/updates", available({ job: updateJob({ automatic: true, started_by: null }), can_apply: false }));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("Updating to Kaeso 40.4.3")).toBeInTheDocument();
    expect(screen.getByText("Updating")).toBeInTheDocument();
    expect(screen.queryByText("40.4.3 available"), "a running update is no release that waits").not.toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    on(
      "GET",
      "instance/updates",
      updates({
        current: "40.4.3",
        updated_at: "2026-10-15T03:04:00Z",
        job: updateJob({ state: "succeeded", step: "online", automatic: true, started_by: null, finished_at: "2026-10-15T03:04:00Z" }),
      }),
    );
    const { queryClient } = await import("~/query");
    await queryClient.invalidateQueries();
    expect(await screen.findByText("Updated 15 Oct 2026; next update window 16 Oct 2026, 03:00.")).toBeInTheDocument();
    expect(screen.getByText("Kaeso 40.4.3")).toBeInTheDocument();
    expect(screen.getByText("Up to date")).toBeInTheDocument();
    expect(screen.queryByText("One step is left")).not.toBeInTheDocument();
  });

  it("offers to load the history again when it fails", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    let failing = true;
    on("GET", "instance/updates/jobs", () => (failing ? apiError(429, "rate_limited", "Too many requests; try again in a minute.") : page([])));
    const { user } = await renderApp(PATH);
    const again = await screen.findByRole("button", { name: "Try again" });
    failing = false;
    await user.click(again);
    expect(await screen.findByText("No updates yet")).toBeInTheDocument();
  });

  it("explains a rolled-back update, what runs now and that the window skips the release", async () => {
    signedIn();
    on(
      "GET",
      "instance/updates",
      available({
        job: updateJob({
          state: "rolled_back",
          step: "migrating",
          reason: "unhealthy",
          detail: "the new gateway reported itself unhealthy",
          automatic: true,
          started_by: null,
          finished_at: "2026-10-15T03:02:00Z",
        }),
      }),
    );
    history();
    await renderApp(PATH);
    expect(await screen.findByText("Kaeso 40.4.3 failed, so the update window skips it.")).toBeInTheDocument();
    expect(screen.getByText("40.4.3 available")).toBeInTheDocument();
    expect(screen.getByText("Rolled back")).toBeInTheDocument();
    expect(screen.getByText("The new version didn't start.")).toBeInTheDocument();
    expect(screen.getByText("Kaeso 40.4.2 runs again, unchanged. The update window skips this release; a newer one installs as usual.")).toBeInTheDocument();
    expect(screen.getByText("the new gateway reported itself unhealthy")).toBeInTheDocument();
    expect(screen.getByText("Update once with the installer, in the install's folder")).toBeInTheDocument();
    expect(document.body.textContent).toContain("curl -fsSL https://kaeso.app/install.sh | sh -s -- --update --version 40.4.3");
  });

  it("says when an update didn't install and that the next window tries again", async () => {
    signedIn();
    on(
      "GET",
      "instance/updates",
      available({ job: updateJob({ state: "failed", step: "downloading", reason: "pull_failed", finished_at: "2026-10-15T03:01:00Z" }) }),
    );
    history();
    await renderApp(PATH);
    expect(await screen.findByText("Not installed")).toBeInTheDocument();
    expect(screen.getByText("The new images couldn't be downloaded.")).toBeInTheDocument();
    expect(screen.getByText("The next update window tries again.")).toBeInTheDocument();
    expect(screen.getByText("40.4.3 installs next")).toBeInTheDocument();
  });

  it("with manual updates, says how an update ended without promising an update window", async () => {
    signedIn();
    const manualSettings = updateSettings({ mode: "manual", next_auto_update_at: null });
    on(
      "GET",
      "instance/updates",
      available({
        settings: manualSettings,
        job: updateJob({ state: "rolled_back", step: "migrating", reason: "unhealthy", finished_at: "2026-10-15T03:02:00Z" }),
      }),
    );
    history();
    await renderApp(PATH);
    expect(await screen.findByText("Kaeso 40.4.2 runs again, unchanged.")).toBeInTheDocument();
    expect(screen.getByText("Kaeso 40.4.3 waits for you to install it.")).toBeInTheDocument();
    expect(screen.queryByText(/update window/i)).not.toBeInTheDocument();
    on(
      "GET",
      "instance/updates",
      available({
        settings: manualSettings,
        job: updateJob({ state: "failed", step: "downloading", reason: "pull_failed", finished_at: "2026-10-15T03:01:00Z" }),
      }),
    );
    const { queryClient } = await import("~/query");
    await queryClient.invalidateQueries();
    expect(await screen.findByText("Nothing changed; Update now tries again.")).toBeInTheDocument();
    expect(screen.queryByText("The next update window tries again.")).not.toBeInTheDocument();
  });

  it("promises no update window or Update now for how an update ended when nothing installs by itself", async () => {
    signedIn();
    const job = (state: "failed" | "rolled_back") => updateJob({ state, step: "downloading", reason: "pull_failed", finished_at: "2026-10-15T03:01:00Z" });
    on("GET", "instance/updates", available({ settings: updateSettings({ check: false, next_auto_update_at: null }), can_apply: false, job: job("failed") }));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("The new images couldn't be downloaded.")).toBeInTheDocument();
    expect(screen.queryByText("The next update window tries again.")).not.toBeInTheDocument();
    expect(screen.queryByText(/Update now tries again/)).not.toBeInTheDocument();
    expect(screen.queryByText(/so the update window skips it/)).not.toBeInTheDocument();
    on(
      "GET",
      "instance/updates",
      available({ settings: updateSettings({ check: false, next_auto_update_at: null }), can_apply: false, job: job("rolled_back") }),
    );
    const { queryClient } = await import("~/query");
    await queryClient.invalidateQueries();
    expect(await screen.findByText(/^Kaeso 40\.4\.2 runs again, unchanged\.$/)).toBeInTheDocument();
    expect(screen.queryByText(/update window skips/)).not.toBeInTheDocument();
  });

  it("keeps the confirmation open when the updater refuses to start, and says why", async () => {
    signedIn();
    on("GET", "instance/updates", available({ latest: release({ notes: " " }), releases: [release({ notes: " " })] }));
    history();
    on("POST", "instance/updates/apply", apiError(409, "conflict", "The updater is busy with another update; try again later."));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Update now" }));
    const confirm = await screen.findByRole("dialog", { name: "Update to Kaeso 40.4.3?" });
    expect(within(confirm).getByText("This release has no notes.")).toBeInTheDocument();
    await user.click(within(confirm).getByRole("button", { name: "Update now" }));
    expect(await notifications().findByText("The updater is busy with another update; try again later.")).toBeInTheDocument();
    expect(screen.getByRole("dialog", { name: "Update to Kaeso 40.4.3?" })).toBeInTheDocument();
  });

  it("says when the previous version doesn't come back", async () => {
    signedIn();
    on("GET", "instance/updates", updates({ job: updateJob({ state: "rollback_failed", step: "migrating", finished_at: "2026-10-15T12:02:00Z" }) }));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("Rollback failed")).toBeInTheDocument();
    expect(screen.getByText("The update didn't finish.")).toBeInTheDocument();
    expect(screen.getByText("The previous version didn't start again; follow the upgrade guide to recover.")).toBeInTheDocument();
  });

  it("hands a gateway that may have migrated the database to a person", async () => {
    signedIn();
    on(
      "GET",
      "instance/updates",
      updates({
        current: "40.4.3",
        job: updateJob({
          state: "needs_attention",
          step: "migrating",
          reason: "migrated",
          detail: "the new gateway was not healthy within 600 seconds",
          finished_at: "2026-10-15T12:02:00Z",
        }),
      }),
    );
    history();
    await renderApp(PATH);
    expect(await screen.findByText("Needs attention")).toBeInTheDocument();
    expect(
      screen.getByText("The new gateway may have migrated the database, so Kaeso 40.4.2 wasn't started again; follow the upgrade guide."),
    ).toBeInTheDocument();
    expect(screen.queryByText("Kaeso 40.4.2 runs again, unchanged.")).not.toBeInTheDocument();
  });

  it("names no migration when something else needs attention", async () => {
    signedIn();
    on(
      "GET",
      "instance/updates",
      updates({
        job: updateJob({
          state: "needs_attention",
          step: "online",
          reason: "state_unwritable",
          detail: "the maintenance flag could not be removed",
          finished_at: "2026-10-15T12:02:00Z",
        }),
      }),
    );
    history();
    await renderApp(PATH);
    expect(await screen.findByText("Kaeso needs someone to look at its containers; the detail below says what happened.")).toBeInTheDocument();
    expect(screen.queryByText(/may have migrated the database/)).not.toBeInTheDocument();
  });

  it("says what is left when the new version runs but compose.yaml couldn't be written", async () => {
    signedIn();
    on(
      "GET",
      "instance/updates",
      updates({
        current: "40.4.3",
        updated_at: "2026-10-15T12:02:00Z",
        job: updateJob({
          state: "succeeded",
          step: "online",
          reason: "compose_unwritable",
          detail: "40.4.3 runs, but compose.yaml cannot be written: read-only file system",
          finished_at: "2026-10-15T12:02:00Z",
        }),
      }),
    );
    history();
    await renderApp(PATH);
    expect(await screen.findByText("One step is left")).toBeInTheDocument();
    expect(screen.getByText("The updater couldn't write compose.yaml.")).toBeInTheDocument();
    expect(screen.getByText("Download the compose.yaml of Kaeso 40.4.3 over the install's.")).toBeInTheDocument();
  });

  it("leaves out how an update ended once the install has moved past it", async () => {
    signedIn();
    const ended = [
      updateJob({ state: "rolled_back", from: "40.4.1", to: "40.4.2", reason: "unhealthy", finished_at: "2026-10-14T03:02:00Z" }),
      updateJob({ state: "failed", from: "40.4.1", to: "40.4.2", reason: "pull_failed", finished_at: "2026-10-14T03:02:00Z" }),
      updateJob({ state: "succeeded", from: "40.4.0", to: "40.4.1", reason: "compose_unwritable", finished_at: "2026-10-14T03:02:00Z" }),
      updateJob({ state: "needs_attention", from: "40.4.0", to: "40.4.1", reason: "unhealthy", finished_at: "2026-10-14T03:02:00Z" }),
      updateJob({ state: "succeeded", step: "online", from: "40.4.1", to: "40.4.2", finished_at: "2026-10-14T03:02:00Z" }),
    ];
    let job = 0;
    on("GET", "instance/updates", () => updates({ job: ended[job] ?? null }));
    history();
    await renderApp(PATH);
    const { queryClient } = await import("~/query");
    for (; job < ended.length; job += 1) {
      await queryClient.invalidateQueries();
      expect(await screen.findByText("Up to date")).toBeInTheDocument();
      expect(screen.queryByRole("heading", { name: /Rolled back|Not installed|One step is left|Needs attention/ })).not.toBeInTheDocument();
      expect(screen.queryByText(/Rolled back|One step is left|Needs attention|The next update window tries again/)).not.toBeInTheDocument();
    }
  });

  it("sends a major release to the upgrade guide", async () => {
    signedIn();
    on(
      "GET",
      "instance/updates",
      available({
        manual: "major",
        can_apply: false,
        latest: release({ version: "41.0.0", major: true }),
        releases: [release({ version: "41.0.0", major: true })],
      }),
    );
    history();
    await renderApp(PATH);
    expect(await screen.findByText("Update with the installer")).toBeInTheDocument();
    expect(screen.getByText("Kaeso 41.0.0 is a new major version; it waits for you.")).toBeInTheDocument();
    expect(screen.getByText("41.0.0 available")).toBeInTheDocument();
    expect(screen.getByText("Kaeso 41.0.0 is a new major version: read the upgrade guide, then update with the installer.")).toBeInTheDocument();
    expect(screen.getByText("Then update, in the install's folder")).toBeInTheDocument();
    expect(document.body.textContent).toContain("curl -fsSL https://kaeso.app/install.sh | sh -s -- --update --version 41.0.0");
    expect(screen.getByRole("link", { name: /Open the upgrade guide/ })).toHaveAttribute("href", "https://docs.kaeso.app/self-hosting/upgrades");
    expect(screen.getByText("Major version")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Update to/ })).not.toBeInTheDocument();
  });

  it("shows a Helm install the helm upgrade that updates it, never the installer or the updater", async () => {
    signedIn();
    on("GET", "instance/updates", available({ installed_with: "helm", can_apply: false, updater: { state: "not_installed", version: null } }));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("This install runs on Kubernetes; update it with Helm.")).toBeInTheDocument();
    expect(screen.getByText("Update with Helm, with your release's name and namespace")).toBeInTheDocument();
    expect(document.body.textContent).toContain(
      "helm upgrade kaeso oci://ghcr.io/logicplanes/charts/kaeso --namespace kaeso --version 40.4.3 --reset-then-reuse-values",
    );
    expect(document.body.textContent).not.toContain("install.sh");
    expect(screen.queryByText("Turn the updater on, in the install's folder")).not.toBeInTheDocument();
    expect(screen.queryByText("Update window"), "Helm, not the updater, updates it").not.toBeInTheDocument();
    expect(screen.queryByText(/Next update window/)).not.toBeInTheDocument();
  });

  it("sends a Helm install's major release and manual steps to the upgrade guide, then to Helm", async () => {
    signedIn();
    const major = release({ version: "41.0.0", major: true });
    on("GET", "instance/updates", available({ installed_with: "helm", manual: "major", can_apply: false, latest: major, releases: [major] }));
    history();
    const { router } = await renderApp(PATH);
    expect(await screen.findByText("Update with Helm")).toBeInTheDocument();
    expect(screen.getByText("Kaeso 41.0.0 is a new major version: read the upgrade guide, then update with Helm.")).toBeInTheDocument();
    expect(document.body.textContent).toContain("--version 41.0.0 --reset-then-reuse-values");
    on("GET", "instance/updates", available({ installed_with: "helm", manual: "manual_steps", can_apply: false }));
    await router.invalidate();
    const { queryClient } = await import("~/query");
    await queryClient.invalidateQueries();
    expect(await screen.findByText("A release on the way asks for steps of its own: follow the upgrade guide, then update with Helm.")).toBeInTheDocument();
  });

  it("names manual steps on the way", async () => {
    signedIn();
    on("GET", "instance/updates", available({ manual: "manual_steps", can_apply: false }));
    history();
    await renderApp(PATH);
    expect(
      await screen.findByText("A release on the way asks for steps of its own: follow the upgrade guide, then update with the installer."),
    ).toBeInTheDocument();
    expect(screen.getByText("Kaeso 40.4.3 needs steps by hand; it waits for you.")).toBeInTheDocument();
  });

  it("names each release's notes when several are on the way, each with its own link", async () => {
    signedIn();
    const newer = release({ version: "40.5.0", url: "https://github.com/logicplanes/kaeso/releases/tag/v40.5.0" });
    on("GET", "instance/updates", available({ latest: newer, releases: [newer, release()] }));
    history();
    await renderApp(PATH);
    const header = (await screen.findByRole("heading", { name: "Kaeso 40.5.0" })).closest("header") as HTMLElement;
    expect(within(header).queryByRole("link")).not.toBeInTheDocument();
    for (const version of ["40.5.0", "40.4.3"]) {
      const notes = screen.getByRole("region", { name: `Release notes of ${version}` });
      expect(within(notes).getByText(version)).toBeInTheDocument();
      expect(within(notes).getByRole("link", { name: /On GitHub/ })).toHaveAttribute("href", `https://github.com/logicplanes/kaeso/releases/tag/v${version}`);
    }
  });

  it("offers no GitHub link for the one release when it has none", async () => {
    signedIn();
    const r = release({ url: "" });
    on("GET", "instance/updates", available({ latest: r, releases: [r] }));
    history();
    await renderApp(PATH);
    const header = (await screen.findByRole("heading", { name: "Kaeso 40.4.3" })).closest("header") as HTMLElement;
    expect(within(header).queryByRole("link")).not.toBeInTheDocument();
    expect(screen.queryByRole("link", { name: /On GitHub/ })).not.toBeInTheDocument();
  });

  it("names releases without a manifest", async () => {
    signedIn();
    on("GET", "instance/updates", available({ manual: "not_prepared", can_apply: false, releases: [release({ notes: " ", prerelease: true })] }));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("The updater can't install this release: update with the installer.")).toBeInTheDocument();
    expect(screen.getByText("The updater can't install Kaeso 40.4.3; it waits for you.")).toBeInTheDocument();
    expect(screen.getByText("This release has no notes.")).toBeInTheDocument();
    expect(screen.getByText("Pre-release")).toBeInTheDocument();
  });

  it("shows the one command that turns the updater on when it's off", async () => {
    signedIn();
    on("GET", "instance/updates", available({ can_apply: false, updater: { state: "not_installed", version: null } }));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("The updater is off; run the installer with --updater to turn it on.")).toBeInTheDocument();
    expect(screen.getByText("Turn the updater on, in the install's folder")).toBeInTheDocument();
    expect(document.body.textContent).toContain("curl -fsSL https://kaeso.app/install.sh | sh -s -- --updater");
    expect(screen.getByRole("link", { name: /How the updater works/ })).toHaveAttribute("href", "https://docs.kaeso.app/self-hosting/upgrades#the-updater");
    expect(screen.queryByText(/releases\/download/)).not.toBeInTheDocument();
  });

  it("shows how to start the updater again when it doesn't answer", async () => {
    signedIn();
    on("GET", "instance/updates", available({ can_apply: false, updater: { state: "unreachable", version: null } }));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("The updater doesn't answer; check that its container runs.")).toBeInTheDocument();
    expect(screen.getByText("40.4.3 available")).toBeInTheDocument();
    expect(screen.getByText("Start the updater again, in the install's folder")).toBeInTheDocument();
    expect(document.body.textContent).toContain("docker compose up -d --wait");
    expect(screen.queryByText(/releases\/download/)).not.toBeInTheDocument();
  });

  it("says when the last check failed", async () => {
    signedIn();
    on(
      "GET",
      "instance/updates",
      updates({
        state: "unknown",
        check: {
          last_checked_at: "2026-10-15T11:00:00Z",
          last_success_at: null,
          next_check_at: null,
          error: "api.github.com cannot be reached (no connection)",
        },
      }),
    );
    history();
    const { user } = await renderApp(PATH);
    const failed = await screen.findByText("The last release check failed; Kaeso tries again shortly.");
    await hoverReason(user, failed, "api.github.com can't be reached: no connection");
  });

  it("says when it never looked and that checks are off, and keeps the settings a manual check uses", async () => {
    signedIn();
    on(
      "GET",
      "instance/updates",
      updates({
        state: "unknown",
        settings: updateSettings({ check: false }),
        check: { last_checked_at: null, last_success_at: null, next_check_at: null, error: null },
      }),
    );
    history();
    await renderApp(PATH);
    expect(await screen.findByText("Checking is off in the gateway's configuration.")).toBeInTheDocument();
    expect(screen.queryByText("Up to date")).not.toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "Releases" })).toBeEnabled();
    expect(screen.getByRole("combobox", { name: "How often" })).toBeEnabled();
    expect(screen.getByText("When updates install by themselves, in UTC time.")).toBeInTheDocument();
  });

  it("leaves a release found before checks were turned off to an admin, with the installer command that updates once", async () => {
    signedIn();
    on("GET", "instance/updates", available({ settings: updateSettings({ check: false, next_auto_update_at: null }) }));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("40.4.3 available")).toBeInTheDocument();
    expect(screen.queryByText("40.4.3 installs next")).not.toBeInTheDocument();
    expect(screen.getByText("Checking is off in the gateway's configuration.")).toBeInTheDocument();
    expect(screen.getByText("Update once with the installer, in the install's folder")).toBeInTheDocument();
    expect(document.body.textContent).toContain("curl -fsSL https://kaeso.app/install.sh | sh -s -- --update --version 40.4.3");
    const nav = await screen.findByRole("navigation", { name: "Settings" }).catch(() => screen.findByRole("complementary", { name: "Settings" }));
    const link = await within(nav).findByRole("link", { name: /Updates/ });
    await waitFor(() => expect(within(link).getByText("New")).toBeInTheDocument());
    expect(requests("POST", "instance/updates/apply")).toHaveLength(0);
  });

  it("shows what's new in the running version again", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    history();
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "What's new" }));
    const dialog = await screen.findByRole("dialog", { name: "What's new in Kaeso" });
    expect(within(dialog).getByText("Published 1 Oct 2026")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Continue" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "What's new in Kaeso" })).not.toBeInTheDocument());
    await user.click(screen.getByRole("button", { name: "What's new" }));
    expect(await screen.findByRole("dialog", { name: "What's new in Kaeso" })).toBeInTheDocument();
  });

  it("changes the settings and says what changed", async () => {
    signedIn();
    let current = updateSettings();
    on("GET", "instance/updates", () => updates({ settings: current }));
    history();
    on("PATCH", "instance/updates/settings", ({ body }: { body: Partial<UpdatesView["settings"]> }) => {
      current = { ...current, ...body };
      return updates({ settings: current });
    });
    const { user } = await renderApp(PATH);
    await choose(user, "Releases", "Stable and pre-releases");
    expect(await screen.findByText("Channel saved")).toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("combobox", { name: "Releases" })).toHaveTextContent("Stable and pre-releases"));
    await choose(user, "Releases", "Stable releases");
    await waitFor(() => expect(requests("PATCH", "instance/updates/settings")).toHaveLength(2));
    expect(requests("PATCH", "instance/updates/settings").map((r) => r.body)).toEqual([{ channel: "prerelease" }, { channel: "stable" }]);
    expect(screen.queryAllByRole("switch").map((s) => s.getAttribute("aria-label"))).toEqual(["Send the usage report", "Let people send feedback"]);
    expect(screen.queryByText("Updater")).not.toBeInTheDocument();
  });

  it("shows the one installer command that updates once when the updater is too old for the release", async () => {
    signedIn();
    on("GET", "instance/updates", available({ can_apply: false, updater: { state: "outdated", version: "40.4.0" } }));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("This release needs a newer updater; update once with the installer.")).toBeInTheDocument();
    expect(screen.getByText("40.4.3 available")).toBeInTheDocument();
    expect(screen.getByText("Update once with the installer, in the install's folder")).toBeInTheDocument();
    expect(document.body.textContent).toContain("curl -fsSL https://kaeso.app/install.sh | sh -s -- --update --version 40.4.3");
    expect(screen.queryByText(/releases\/download/)).not.toBeInTheDocument();
  });

  it("says the updater is off while nothing waits, so updates don't install by themselves", async () => {
    signedIn();
    on("GET", "instance/updates", updates({ updater: { state: "not_installed", version: null } }));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("The updater is off; run the installer with --updater to turn it on.")).toBeInTheDocument();
    expect(screen.getByText("Up to date")).toBeInTheDocument();
    expect(screen.getByText("Update window")).toBeInTheDocument();
    expect(screen.queryByText(/Next update window/)).not.toBeInTheDocument();
  });

  it("says nothing of an outdated updater while no release needs a newer one", async () => {
    signedIn();
    on("GET", "instance/updates", updates({ updater: { state: "outdated", version: "40.4.0" } }));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("Next update window 16 Oct 2026, 03:00.")).toBeInTheDocument();
    expect(screen.queryByText(/newer updater/)).not.toBeInTheDocument();
  });

  it("installs updates in the window you set", async () => {
    signedIn();
    let current = updateSettings();
    on("GET", "instance/updates", () => updates({ settings: current }));
    history();
    on("PATCH", "instance/updates/settings", ({ body }: { body: Partial<UpdatesView["settings"]> }) => {
      current = {
        ...current,
        ...body,
        schedule: { ...current.schedule, ...(body.schedule ?? {}), timezone: "Europe/Berlin" },
        next_auto_update_at: "2026-10-18T01:00:00Z",
      };
      return updates({ settings: current });
    });
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("Update window")).toBeInTheDocument();
    expect(screen.getByText("When updates install by themselves, in UTC time.")).toBeInTheDocument();
    expect(screen.getByText("Next update window 16 Oct 2026, 03:00.")).toBeInTheDocument();
    await choose(user, "How often", "Weekly");
    expect(await screen.findByText("Update window saved")).toBeInTheDocument();
    expect(await screen.findByText("When updates install by themselves, in Europe/Berlin time.")).toBeInTheDocument();
    expect(screen.getByText("Next update window 18 Oct 2026, 01:00.")).toBeInTheDocument();
    await choose(user, "Day", "Sunday");
    await choose(user, "Time", "05:00");
    await waitFor(() => expect(requests("PATCH", "instance/updates/settings")).toHaveLength(3));
    await choose(user, "How often", "Daily");
    await waitFor(() => expect(requests("PATCH", "instance/updates/settings")).toHaveLength(4));
    expect(requests("PATCH", "instance/updates/settings").map((r) => r.body)).toEqual([
      { schedule: { frequency: "weekly", weekday: "monday", hour: 3 } },
      { schedule: { frequency: "weekly", weekday: "sunday", hour: 3 } },
      { schedule: { frequency: "weekly", weekday: "sunday", hour: 5 } },
      { schedule: { frequency: "daily", weekday: "sunday", hour: 5 } },
    ]);
  });

  it("says nothing of a window when none is planned", async () => {
    signedIn();
    on(
      "GET",
      "instance/updates",
      updates({
        settings: updateSettings({ next_auto_update_at: null }),
        updated_at: "2026-10-15T03:04:00Z",
        check: { last_checked_at: null, last_success_at: null, next_check_at: null, error: null },
        state: "unknown",
      }),
    );
    history();
    await renderApp(PATH);
    expect(await screen.findByText("Kaeso 40.4.2")).toBeInTheDocument();
    expect(screen.queryByText(/next update window/i)).not.toBeInTheDocument();
    expect(screen.queryByText(/Not checked/)).not.toBeInTheDocument();
  });

  it("lists past updates with who started them and how they ended", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    history([
      updateJob({ id: "upd_3", state: "rollback_failed", reason: "unhealthy", finished_at: "2026-10-15T12:05:00Z" }),
      updateJob({ id: "upd_2", state: "failed", reason: "unverified", started_by: null, finished_at: "2026-10-15T12:04:00Z" }),
      updateJob({ id: "upd_1", state: "succeeded", step: "online", from: "40.4.1", to: "40.4.2", finished_at: "2026-10-15T12:03:00Z" }),
      updateJob({
        id: "upd_0",
        state: "succeeded",
        step: "online",
        from: "40.4.0",
        to: "40.4.1",
        started_by: null,
        automatic: true,
        finished_at: "2026-10-14T03:03:00Z",
      }),
    ]);
    const { user } = await renderApp(PATH);
    const table = await screen.findByRole("table", { name: "History" });
    expect(await within(table).findByText("40.4.1 to 40.4.2")).toBeInTheDocument();
    expect(within(table).getAllByText("Updated")).toHaveLength(2);
    expect(within(table).getByText("Rollback failed")).toBeInTheDocument();
    expect(within(table).getByText("Deleted user")).toBeInTheDocument();
    expect(within(table).getByText("Automatically")).toBeInTheDocument();
    await hoverReason(user, within(table).getByText("Not installed"), "The release's signatures didn't check out, so nothing was installed.");
  });

  it("says when the update status couldn't load, and keeps the link to GitHub where it stood, without a count", async () => {
    signedIn();
    on("GET", "instance/updates", apiError(429, "rate_limited", "Too many requests; try again in a minute."));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("The update status couldn't load")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Star on GitHub (opens in a new tab)" })).toHaveAttribute("href", "https://github.com/logicplanes/kaeso");
  });

  it("holds the GitHub count's place while the update status loads, so it never moves", async () => {
    signedIn();
    let answer: (value: unknown) => void = () => undefined;
    const late = new Promise((resolve) => (answer = resolve));
    on("GET", "instance/updates", () => late);
    history();
    await renderApp(PATH);
    const star = await screen.findByRole("link", { name: /Star on GitHub/ });
    expect(star.querySelector("[aria-hidden].animate-skeleton")).not.toBeNull();
    answer(updates({ github_stars: 1234 }));
    expect(await screen.findByRole("link", { name: /Star on GitHub 1\.2K/i })).toBe(star);
  });

  it("links to Kaeso on GitHub in a new tab, without the count while it is below 100", async () => {
    signedIn();
    on("GET", "instance/updates", updates({ github_stars: 99 }));
    history();
    await renderApp(PATH);
    const star = await screen.findByRole("link", { name: "Star on GitHub (opens in a new tab)" });
    expect(star).toHaveAttribute("href", "https://github.com/logicplanes/kaeso");
    expect(star).toHaveAttribute("target", "_blank");
    expect(star).toHaveAttribute("rel", "noopener noreferrer");
  });

  it("links to GitHub without a count when the release feed gave none", async () => {
    signedIn();
    on("GET", "instance/updates", updates({ github_stars: null }));
    history();
    await renderApp(PATH);
    expect(await screen.findByRole("link", { name: "Star on GitHub (opens in a new tab)" })).toBeInTheDocument();
  });

  it("shows the star count from 100 on", async () => {
    signedIn();
    on("GET", "instance/updates", updates({ github_stars: 100 }));
    history();
    await renderApp(PATH);
    expect(await screen.findByRole("link", { name: "Star on GitHub 100 (opens in a new tab)" })).toHaveAttribute(
      "href",
      "https://github.com/logicplanes/kaeso",
    );
  });

  it("writes a large star count short", async () => {
    signedIn();
    on("GET", "instance/updates", updates({ github_stars: 1234 }));
    history();
    await renderApp(PATH);
    expect(await screen.findByRole("link", { name: "Star on GitHub 1.2K (opens in a new tab)" })).toBeInTheDocument();
  });

  it("says Star on GitHub in German, with the count as German writes it", async () => {
    signedIn();
    on("GET", "instance/updates", updates({ github_stars: 12_345 }));
    history();
    await renderApp(PATH, { locale: "de" });
    expect(await screen.findByRole("link", { name: "GitHub-Stern geben 12.345 (öffnet in einem neuen Tab)" })).toHaveAttribute(
      "href",
      "https://github.com/logicplanes/kaeso",
    );
  });

  it("says Star on GitHub in Chinese, with the count as Chinese writes it", async () => {
    signedIn();
    on("GET", "instance/updates", updates({ github_stars: 12_345 }));
    history();
    await renderApp(PATH, { locale: "zh-CN" });
    expect(await screen.findByRole("link", { name: "在 GitHub 上加星标 1.2万 （在新标签页中打开）" })).toHaveAttribute(
      "href",
      "https://github.com/logicplanes/kaeso",
    );
  });

  it("marks Updates in the settings sidebar while a release waits for an admin", async () => {
    signedIn();
    on("GET", "instance/updates", available({ manual: "major", can_apply: false }));
    history();
    await renderApp(PATH);
    const nav = await screen.findByRole("navigation", { name: "Settings" }).catch(() => screen.findByRole("complementary", { name: "Settings" }));
    const link = await within(nav).findByRole("link", { name: /Updates/ });
    await waitFor(() => expect(within(link).getByText("New")).toBeInTheDocument());
  });

  it("leaves Updates in the settings sidebar unmarked while a release installs by itself", async () => {
    signedIn();
    on("GET", "instance/updates", available());
    history();
    await renderApp(PATH);
    expect(await screen.findByText("40.4.3 installs next")).toBeInTheDocument();
    const nav = await screen.findByRole("navigation", { name: "Settings" }).catch(() => screen.findByRole("complementary", { name: "Settings" }));
    const link = await within(nav).findByRole("link", { name: /Updates/ });
    expect(within(link).queryByText("New")).not.toBeInTheDocument();
  });

  it("draws what stands under the history and under the usage report only once those have their height", async () => {
    signedIn();
    const held = () => {
      let answer = () => {};
      return { until: new Promise<void>((resolve) => (answer = resolve)), answer: () => answer() };
    };
    const [jobs, report] = [held(), held()];
    on("GET", "instance/updates", updates());
    on("GET", "instance/updates/jobs", async () => (await jobs.until, page([])));
    on("GET", "instance/usage-report", async () => (await report.until, usageReport()));
    await renderApp(PATH);
    const heading = (name: string) => screen.queryByRole("heading", { name });
    expect(await screen.findByRole("heading", { name: "History" })).toBeInTheDocument();
    expect(requests("GET", "instance/usage-report")).toHaveLength(1);
    expect(requests("GET", "instance/feedback")).toHaveLength(1);
    expect(heading("Anonymous usage report")).not.toBeInTheDocument();
    jobs.answer();
    expect(await screen.findByText("No updates yet")).toBeInTheDocument();
    expect(heading("Anonymous usage report")).toBeInTheDocument();
    expect(heading("Feedback from the console")).not.toBeInTheDocument();
    report.answer();
    expect(await screen.findByRole("heading", { name: "Feedback from the console" })).toBeInTheDocument();
    expect(screen.getByText("What Kaeso sends update.kaeso.app next")).toBeInTheDocument();
  });

  it("shows the usage report exactly as it would be sent, and withdraws as easily as it agreed", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    history();
    on("PATCH", "instance/usage-report", usageReport({ enabled: false, sending: false, next_at: null }));
    const { user } = await renderApp(PATH);
    expect(await screen.findByRole("heading", { name: "Anonymous usage report" })).toBeInTheDocument();
    expect(await screen.findByText("What Kaeso sends update.kaeso.app next")).toBeInTheDocument();
    const preview = screen.getByText("What Kaeso sends update.kaeso.app next").closest("figure, section, div")?.parentElement as HTMLElement;
    expect(preview).toHaveTextContent('"schema": 2');
    expect(preview).toHaveTextContent('"deploy": "compose"');
    expect(preview).not.toHaveTextContent("install");
    expect(screen.getByText(/^Next 16 Oct 2026/)).toBeInTheDocument();
    const section = screen.getByRole("heading", { name: "Anonymous usage report" }).closest("section") as HTMLElement;
    expect(within(section).getByText("Not yet")).toBeInTheDocument();
    expect(within(section).getByRole("link", { name: /What's sent/ })).toHaveAttribute("href", "https://docs.kaeso.app/self-hosting/usage-report");
    const toggle = screen.getByRole("switch", { name: "Send the usage report" });
    expect(toggle).toBeChecked();
    await user.click(toggle);
    await waitFor(() => expect(requests("PATCH", "instance/usage-report").map((r) => r.body)).toEqual([{ enabled: false }]));
    expect(await notifications().findByText("Kaeso doesn't send the usage report")).toBeInTheDocument();
  });

  it.each([
    ["config", "Off in the gateway's configuration (KAESO_USAGE_REPORT)."],
    ["update_checks", "Off while release checks are off in the gateway's configuration."],
    ["release_server", "Off: the release list comes from GitHub, which takes no reports."],
  ] as const)("says when %s turns the usage report off besides the switch", async (stopped_by, text) => {
    signedIn();
    on("GET", "instance/updates", updates());
    history();
    on(
      "GET",
      "instance/usage-report",
      usageReport({ stopped_by, sending: false, next_at: null, destination: stopped_by === "release_server" ? null : "https://update.kaeso.app/v1/reports" }),
    );
    await renderApp(PATH);
    expect(await screen.findByText(text)).toBeInTheDocument();
    const toggle = screen.getByRole("switch", { name: "Send the usage report" });
    expect(toggle).not.toBeChecked();
    expect(toggle).toHaveAttribute("aria-disabled", "true");
  });

  it("leaves the switch to the configuration when it turns the report on", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    history();
    on("GET", "instance/usage-report", usageReport({ config: true, enabled: false }));
    await renderApp(PATH);
    expect(await screen.findByText("On in the gateway's configuration (KAESO_USAGE_REPORT=on).")).toBeInTheDocument();
    const toggle = screen.getByRole("switch", { name: "Send the usage report" });
    expect(toggle).toBeChecked();
    expect(toggle).toHaveAttribute("aria-disabled", "true");
  });

  it("names a mirror that gets the report, the last report and why it wasn't taken", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    history();
    on(
      "GET",
      "instance/usage-report",
      usageReport({
        destination: "https://mirror.example.com/v1/reports",
        last_sent_at: "2026-10-14T12:20:00Z",
        last_error: "mirror.example.com answered 404",
      }),
    );
    await renderApp(PATH);
    expect(await screen.findByText("What Kaeso sends mirror.example.com next")).toBeInTheDocument();
    expect(screen.getByText("The last report wasn't taken: mirror.example.com answered 404")).toBeInTheDocument();
    expect(screen.getByText(/^14 Oct 2026/)).toBeInTheDocument();
  });

  it("offers no install id to replace", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    history();
    await renderApp(PATH);
    await screen.findByRole("heading", { name: "Anonymous usage report" });
    expect(screen.queryByRole("button", { name: /install id/i })).not.toBeInTheDocument();
    expect(screen.queryByText(/install id/i)).not.toBeInTheDocument();
  });

  it("turns the usage report on, and says nothing is sent until an instance admin does", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    history();
    let current = usageReport({ enabled: false, sending: false, next_at: null });
    on("GET", "instance/usage-report", () => current);
    let answer: (value: unknown) => void = () => undefined;
    on("PATCH", "instance/usage-report", () => new Promise((resolve) => (answer = resolve)));
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("Nothing is sent until an instance admin turns it on.")).toBeInTheDocument();
    const toggle = screen.getByRole("switch", { name: "Send the usage report" });
    expect(toggle).not.toBeChecked();
    await user.click(toggle);
    await waitFor(() => expect(toggle).toHaveAttribute("data-saving", "on"));
    expect(toggle, "nothing is sent yet").not.toBeChecked();
    current = usageReport({ last_sent_at: "2026-10-15T11:00:00Z" });
    answer(current);
    await waitFor(() => expect(toggle).toBeChecked());
    await waitFor(() => expect(requests("PATCH", "instance/usage-report").map((r) => r.body)).toEqual([{ enabled: true }]));
    expect(await notifications().findByText("Kaeso sends the usage report once a day")).toBeInTheDocument();
  });

  it("names the day the last report went out, and the rhythm before the first is planned", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    history();
    on("GET", "instance/usage-report", usageReport({ next_at: null, last_sent_at: "2026-10-14T12:20:00Z" }));
    await renderApp(PATH);
    expect(await screen.findByText("Once a day, after a release check; never names, addresses or content.")).toBeInTheDocument();
    expect(screen.getByText(/^14 Oct 2026/)).toBeInTheDocument();
    expect(screen.queryByText(/wasn't taken/)).not.toBeInTheDocument();
  });

  it("says when the usage report can't load", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    history();
    on("GET", "instance/usage-report", apiError(500, "internal", "Something went wrong."));
    await renderApp(PATH);
    expect(await screen.findByText("The usage report couldn't load")).toBeInTheDocument();
  });
});
