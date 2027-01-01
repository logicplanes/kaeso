import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, screen, waitFor, within } from "@testing-library/react";
import { queryClient } from "~/query";
import { signedIn } from "~/test/fixtures";
import { available, release, updateJob, updateSettings, updates, usageReport } from "~/test/fixtures/instance-account";
import { fill, notifications } from "~/test/fixtures/org";
import { signedInReply } from "~/test/fixtures/public";
import { apiError, on, page, requests } from "~/test/network";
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

const head = () => screen.findByRole("region", { name: "Version" });
const manualSettings = updateSettings({ mode: "manual", next_auto_update_at: null });
const past = () => screen.findByRole("list", { name: "Updates so far" });
const refetched = async () => (await import("~/query")).queryClient.invalidateQueries();

const NOTES = `You can run a Kaeso of your own.

### Highlights

- **Set up in the app.** Choose to run Kaeso on your computer. More follows.
- **Share with one press.** Copy link makes the link.

### Fixed

- Streams keep their last chunk when a provider closes early.`;

// What "tomorrow" and "2 min ago" are counted from; the page's own timers go on.
const zone = process.env.TZ;
beforeEach(() => {
  process.env.TZ = "UTC";
  vi.useFakeTimers({ now: new Date("2026-10-15T12:02:00Z"), toFake: ["Date"] });
});
afterEach(() => {
  vi.useRealTimers();
  if (zone === undefined) delete process.env.TZ;
  else process.env.TZ = zone;
});

describe("instance updates page", () => {
  it("says a check was just now where the server's clock is ahead of the reader's", async () => {
    signedIn();
    on(
      "GET",
      "instance/updates",
      updates({ check: { last_checked_at: new Date(Date.now() + 14 * 3_600_000).toISOString(), last_success_at: null, next_check_at: null, error: null } }),
    );
    history();
    await renderApp(PATH);
    expect(await screen.findByText("Checked just now")).toBeInTheDocument();
  });

  it("leads with the running version, whether it is up to date and when it was checked, and looks again on Check now", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    on("POST", "instance/updates/check", updates());
    history();
    const { user } = await renderApp(PATH);
    expect(await screen.findByRole("heading", { name: "Updates", level: 1 })).toBeInTheDocument();
    expect(await head()).toHaveTextContent(/^40\.4\.2Up to date·Checked 2 min ago·Check now/);
    expect(within(await head()).queryByText(/update window/i), "nothing waits for it").not.toBeInTheDocument();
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

  it("shows a release that is out as the step from this version to it, with what it brings and when it installs", async () => {
    signedIn();
    const r = release({ notes: NOTES });
    on("GET", "instance/updates", available({ latest: r, releases: [r] }));
    history();
    await renderApp(PATH);
    const card = within(await head());
    expect(card.getByText("40.4.2 to 40.4.3")).toBeInTheDocument();
    expect(card.getByText("Out since today, 12:00")).toBeInTheDocument();
    expect(card.getByText("You can run a Kaeso of your own.")).toBeInTheDocument();
    expect(card.getByText("Set up in the app").nextElementSibling).toHaveTextContent(/^Choose to run Kaeso on your computer\.$/);
    expect(card.getByText("Share with one press")).toBeInTheDocument();
    expect(card.getByText("Installs by itself tomorrow at 03:00")).toBeInTheDocument();
    expect(card.getByRole("button", { name: "Update now" })).not.toHaveClass("material-primary");
    expect(screen.queryByText(/install\.sh/)).not.toBeInTheDocument();
    expect(requests("POST", "instance/updates/apply")).toHaveLength(0);
  });

  it("opens the whole notes beside the page, with their page on GitHub", async () => {
    signedIn();
    const r = release({ notes: NOTES });
    on("GET", "instance/updates", available({ latest: r, releases: [r] }));
    history();
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Release notes" }));
    const sheet = await screen.findByRole("dialog", { name: "Kaeso 40.4.3" });
    const notes = within(sheet).getByRole("region", { name: "Release notes of 40.4.3" });
    expect(await within(notes).findByText("Streams keep their last chunk when a provider closes early.")).toBeInTheDocument();
    expect(within(sheet).getByRole("link", { name: /On GitHub/ })).toHaveAttribute("href", "https://github.com/logicplanes/kaeso/releases/tag/v40.4.3");
    expect(within(sheet).queryByRole("button", { name: "What's new" }), "it doesn't run yet").not.toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("names the other releases on the way and opens the notes of all, each with its own link", async () => {
    signedIn();
    const newer = release({ version: "40.5.0", url: "https://github.com/logicplanes/kaeso/releases/tag/v40.5.0" });
    on("GET", "instance/updates", available({ latest: newer, releases: [newer, release({ notes: " " })] }));
    history();
    const { user } = await renderApp(PATH);
    expect(await head()).toHaveTextContent("Brings 40.4.3 with it. All 2");
    await user.click(screen.getByRole("button", { name: "All 2" }));
    const sheet = await screen.findByRole("dialog", { name: "Release notes" });
    for (const version of ["40.5.0", "40.4.3"]) {
      const notes = within(sheet).getByRole("region", { name: `Release notes of ${version}` });
      expect(within(notes).getByRole("heading", { name: version })).toBeInTheDocument();
      expect(within(notes).getByRole("link", { name: /On GitHub/ })).toHaveAttribute("href", `https://github.com/logicplanes/kaeso/releases/tag/v${version}`);
    }
    expect(within(sheet).getByText("This release has no notes.")).toBeInTheDocument();
  });

  it("opens only the newest one's notes with Release notes", async () => {
    signedIn();
    const newer = release({ version: "40.5.0" });
    on("GET", "instance/updates", available({ latest: newer, releases: [newer, release()] }));
    history();
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Release notes" }));
    expect(await screen.findByRole("dialog", { name: "Kaeso 40.5.0" })).toBeInTheDocument();
  });

  it("offers no GitHub link for a release that has none", async () => {
    signedIn();
    const r = release({ url: "" });
    on("GET", "instance/updates", available({ latest: r, releases: [r] }));
    history();
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Release notes" }));
    expect(within(await screen.findByRole("dialog", { name: "Kaeso 40.4.3" })).queryByRole("link", { name: /On GitHub/ })).not.toBeInTheDocument();
  });

  it("updates now after a confirmation, follows each step on the page and says when it is done", async () => {
    signedIn();
    const r = release({ notes: NOTES });
    on("GET", "instance/updates", available({ latest: r, releases: [r] }));
    history();
    let step = "verifying";
    on("POST", "instance/updates/apply", () => updateJob());
    on("GET", "instance/updates/jobs/:update", () =>
      step === "end" ? updateJob({ state: "succeeded", step: "online", finished_at: "2026-10-15T12:01:00Z" }) : updateJob({ step }),
    );
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Update now" }));
    const confirm = await screen.findByRole("dialog", { name: "Update to Kaeso 40.4.3?" });
    expect(within(confirm).getByText(/Back up PostgreSQL and ClickHouse first/)).toBeInTheDocument();
    expect(within(confirm).getByText(/signed by Kaeso's release workflow/)).toBeInTheDocument();
    expect(within(confirm).getByText("When your last sign-in isn't recent, Kaeso asks you to sign in again first.")).toBeInTheDocument();
    await user.click(within(confirm).getByRole("button", { name: "Update now" }));
    await waitFor(() => expect(requests("POST", "instance/updates/apply").at(-1)?.body).toEqual({ version: "40.4.3" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());

    const steps = await screen.findByRole("list", { name: "Steps" });
    expect(within(steps).getAllByRole("listitem")[0]).toHaveTextContent("Check the signaturesIn progress2 min");
    step = "migrating";
    await waitFor(() => expect(within(steps).getAllByText("Done")).toHaveLength(3), { timeout: 5_000 });
    const now = within(steps).getAllByRole("listitem")[3];
    expect(now).toHaveAttribute("aria-current", "step");
    expect(now).toHaveTextContent(/^Migrate the databaseIn progress\d+ s$/);
    expect(within(steps).getAllByText("Waiting")).toHaveLength(1);
    expect(within(steps).getAllByRole("listitem")[4]).toHaveTextContent("Back online");
    step = "online";
    await waitFor(() => expect(within(steps).getAllByRole("listitem")[4]).toHaveTextContent(/^Online\. The last open answers are finishing\./), {
      timeout: 5_000,
    });
    step = "end";
    expect(await screen.findByText("Updated just now from 40.4.2", {}, { timeout: 5_000 })).toBeInTheDocument();
    expect(within(await head()).getByText("Set up in the app"), "what it brought stays where it stood").toBeInTheDocument();
    const reload = vi.spyOn(window.location, "reload").mockImplementation(() => undefined);
    await user.click(screen.getByRole("button", { name: "Reload the console" }));
    expect(reload).toHaveBeenCalledOnce();
    reload.mockRestore();
  });

  it("keeps the height it had while a release goes from out to installing", async () => {
    signedIn();
    on("GET", "instance/updates", available());
    history();
    on("POST", "instance/updates/apply", () => updateJob());
    on("GET", "instance/updates/jobs/:update", () => updateJob());
    const height = vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(412);
    const { user } = await renderApp(PATH);
    const card = await head();
    expect(card).not.toHaveStyle({ minHeight: "412px" });
    await user.click(screen.getByRole("button", { name: "Update now" }));
    await user.click(within(await screen.findByRole("dialog")).getByRole("button", { name: "Update now" }));
    await screen.findByRole("list", { name: "Steps" });
    expect(await head()).toHaveStyle({ minHeight: "412px" });
    height.mockRestore();
  });

  it("stands in its own outline while the status loads: the head, how and when with its rows, and the history", async () => {
    signedIn();
    let answer = () => {};
    const waits = new Promise<void>((resolve) => (answer = resolve));
    on("GET", "instance/updates", async () => {
      await waits;
      return updates();
    });
    history();
    await renderApp(PATH);
    const names = () => screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent);
    expect(names()).toEqual(["How and when", "Updates so far"]);
    expect(screen.queryByRole("switch")).not.toBeInTheDocument();
    answer();
    expect(await screen.findByRole("switch", { name: "Pre-releases too" })).toBeInTheDocument();
    expect(names().slice(0, 2)).toEqual(["How and when", "Updates so far"]);
  });

  it("holds the place of Release notes until the running version's notes are in", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    history();
    let answer = () => {};
    const waits = new Promise<void>((resolve) => (answer = resolve));
    on("GET", "me/whats-new", async () => {
      await waits;
      return { current: "40.4.2", seen: "40.4.2", releases: [], running: { ...release({ version: "40.4.2" }), art: null }, updated: null };
    });
    await renderApp(PATH);
    const place = within(await head());
    expect(place.queryByRole("button", { name: "Release notes" })).not.toBeInTheDocument();
    expect((await head()).querySelector(".skeleton-plate")).not.toBeNull();
    answer();
    expect(await place.findByRole("button", { name: "Release notes" })).toBeInTheDocument();
    expect((await head()).querySelector(".skeleton-plate")).toBeNull();
  });

  it("keeps the height it had when an update starts by itself while the page stands open, until it is done", async () => {
    signedIn();
    let u = available();
    let job = updateJob({ automatic: true, started_by: null });
    on("GET", "instance/updates", () => u);
    history();
    on("GET", "instance/updates/jobs/:update", () => job);
    const height = vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(412);
    await renderApp(PATH);
    expect(await head()).not.toHaveStyle({ minHeight: "412px" });
    u = available({ job, can_apply: false });
    await refetched();
    await screen.findByRole("list", { name: "Steps" });
    expect(await head()).toHaveStyle({ minHeight: "412px" });
    job = updateJob({ automatic: true, started_by: null, state: "succeeded", step: "online", finished_at: "2026-10-15T12:01:00Z" });
    u = updates({ current: "40.4.3", job });
    expect(await screen.findByText("Updated just now from 40.4.2", {}, { timeout: 5_000 })).toBeInTheDocument();
    expect(await head()).toHaveStyle({ minHeight: "412px" });
    height.mockRestore();
  });

  it("asks for a fresh sign-in before it updates now, then updates", async () => {
    signedIn();
    on("GET", "instance/updates", available({ settings: manualSettings }));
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
    expect(await screen.findByRole("list", { name: "Steps" })).toBeInTheDocument();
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
    expect(await screen.findByText("40.4.2 to 40.4.4")).toBeInTheDocument();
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
    await user.keyboard("{Control>}{Enter}{/Control}");
    await waitFor(() => expect(requests("POST", "instance/updates/apply")).toHaveLength(1));
    expect(await screen.findByRole("list", { name: "Steps" })).toBeInTheDocument();
  });

  it("keeps the confirmation open when the updater refuses to start, and says why", async () => {
    signedIn();
    on("GET", "instance/updates", available({ latest: release({ notes: " " }), releases: [release({ notes: " " })] }));
    history();
    on("POST", "instance/updates/apply", apiError(409, "conflict", "The updater is busy with another update; try again later."));
    const { user } = await renderApp(PATH);
    expect(within(await head()).getByText("This release has no notes.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Update now" }));
    await user.click(within(await screen.findByRole("dialog", { name: "Update to Kaeso 40.4.3?" })).getByRole("button", { name: "Update now" }));
    expect(await notifications().findByText("The updater is busy with another update; try again later.")).toBeInTheDocument();
    expect(screen.getByRole("dialog", { name: "Update to Kaeso 40.4.3?" })).toBeInTheDocument();
  });

  it("follows an update that runs already, through the switch when nothing answers, to how it ended", async () => {
    signedIn();
    let ended = false;
    const end = updateJob({
      state: "rolled_back",
      step: "migrating",
      reason: "unhealthy",
      detail: "the new gateway reported itself unhealthy",
      finished_at: "2026-10-15T12:02:00Z",
    });
    on("GET", "instance/updates", () => available(ended ? { job: end } : { job: updateJob({ step: "switching" }), can_apply: false }));
    history();
    on("GET", "instance/updates/jobs/:update", () => (ended ? end : apiError(503, "unavailable", "Kaeso is being updated; try again in a minute.")));
    await renderApp(PATH);
    const steps = await screen.findByRole("list", { name: "Steps" });
    expect(within(steps).getAllByRole("listitem")[2], "it ran before the page opened, so it has no time").toHaveTextContent(
      /^Switch to the new versionIn progress$/,
    );
    expect(within(await head()).getByText("Updating since 12:00")).toBeInTheDocument();
    expect(await screen.findByText("Kaeso is switching over; this page comes back by itself.", {}, { timeout: 5_000 })).toBeInTheDocument();
    ended = true;
    expect(await screen.findByText("40.4.2 runs again, unchanged", {}, { timeout: 5_000 })).toBeInTheDocument();
    expect(screen.getByText("The new version didn't start")).toBeInTheDocument();
    expect(screen.queryByRole("list", { name: "Steps" })).not.toBeInTheDocument();
  });

  it("goes on without the update's own answer when the status says how it ended, and names no notes where no release is offered", async () => {
    signedIn();
    let status = updates({ job: updateJob({ step: "downloading" }) });
    on("GET", "instance/updates", () => status);
    history();
    on("GET", "instance/updates/jobs/:update", apiError(503, "unavailable", "Kaeso is being updated; try again in a minute."));
    await renderApp(PATH);
    expect(await screen.findByRole("list", { name: "Steps" })).toBeInTheDocument();
    status = updates({ job: updateJob({ state: "failed", step: "downloading", finished_at: "2026-10-15T12:01:00Z" }) });
    // Not waited for: the update's own answer never comes, and is asked for until it does.
    void refetched();
    expect(await screen.findByText("40.4.2 runs on, unchanged")).toBeInTheDocument();
    expect(screen.getByText("The update didn't finish")).toBeInTheDocument();
    expect(screen.queryByRole("list", { name: "Steps" })).not.toBeInTheDocument();
  });

  it("with manual updates, leaves each release to an admin, with Update now and no update window", async () => {
    signedIn();
    on("GET", "instance/updates", available({ settings: manualSettings }));
    history();
    await renderApp(PATH);
    expect(within(await head()).getByText("Waits for you; nothing installs by itself")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Update now" })).toHaveClass("material-primary");
    expect(screen.getByRole("radio", { name: "Manually" })).toBeChecked();
    expect(screen.getByText("Nothing installs until an admin presses Update now.")).toBeInTheDocument();
    expect(screen.queryByText("Update window")).not.toBeInTheDocument();
    expect(screen.queryByText(/install\.sh/), "the updater installs it, so no command by hand").not.toBeInTheDocument();
    const nav = await screen.findByRole("navigation", { name: "Settings" }).catch(() => screen.findByRole("complementary", { name: "Settings" }));
    const link = await within(nav).findByRole("link", { name: /Updates/ });
    await waitFor(() => expect(within(link).getByText("New")).toBeInTheDocument());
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
    const mode = within(await screen.findByRole("radiogroup", { name: "How updates install" }));
    expect(mode.getByRole("radio", { name: "Automatically" })).toBeChecked();
    expect(screen.getByText("A new major version always waits for you.")).toBeInTheDocument();
    await user.click(mode.getByRole("radio", { name: "Manually" }));
    expect(await notifications().findByText("You now install each update yourself")).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByText("Update window")).not.toBeInTheDocument());
    await user.click(mode.getByRole("radio", { name: "Automatically" }));
    expect(await notifications().findByText("Updates now install automatically")).toBeInTheDocument();
    expect(await screen.findByText("Update window")).toBeInTheDocument();
    expect(requests("PATCH", "instance/updates/settings").map((r) => r.body)).toEqual([{ mode: "manual" }, { mode: "automatic" }]);
  });

  it("needs the updater before updates can install automatically again", async () => {
    signedIn();
    on("GET", "instance/updates", updates({ settings: manualSettings, updater: { state: "not_installed", version: null } }));
    history();
    await renderApp(PATH);
    const mode = within(await screen.findByRole("radiogroup", { name: "How updates install" }));
    expect(mode.getByRole("radio", { name: "Automatically" })).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByText("Without the updater, you run the installer.")).toBeInTheDocument();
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
    expect(await screen.findByText("Kaeso may be away for a minute; times are UTC.")).toBeInTheDocument();
    expect(screen.queryByText(/for you$/)).not.toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "Day" })).toHaveTextContent("Every day");
    await choose(user, "Day", "Every Sunday");
    expect(await screen.findByText("Update window saved")).toBeInTheDocument();
    expect(await screen.findByText("Kaeso may be away for a minute; times are Europe/Berlin.")).toBeInTheDocument();
    expect(screen.getByText("01:00 for you"), "the browser is in UTC here").toBeInTheDocument();
    await choose(user, "Time", "05:00");
    await waitFor(() => expect(requests("PATCH", "instance/updates/settings")).toHaveLength(2));
    await choose(user, "Day", "Every day");
    await waitFor(() => expect(requests("PATCH", "instance/updates/settings")).toHaveLength(3));
    expect(requests("PATCH", "instance/updates/settings").map((r) => r.body)).toEqual([
      { schedule: { frequency: "weekly", weekday: "sunday", hour: 3 } },
      { schedule: { frequency: "weekly", weekday: "sunday", hour: 5 } },
      { schedule: { frequency: "daily", weekday: "sunday", hour: 5 } },
    ]);
  });

  it("offers pre-releases too once they are turned on, and says what changed", async () => {
    signedIn();
    let current = updateSettings();
    on("GET", "instance/updates", () => updates({ settings: current }));
    history();
    on("PATCH", "instance/updates/settings", ({ body }: { body: Partial<UpdatesView["settings"]> }) => {
      current = { ...current, ...body };
      return updates({ settings: current });
    });
    const { user } = await renderApp(PATH);
    const pre = await screen.findByRole("switch", { name: "Pre-releases too" });
    expect(pre).not.toBeChecked();
    await user.click(pre);
    expect(await notifications().findByText("Pre-releases are offered too")).toBeInTheDocument();
    await waitFor(() => expect(pre).toBeChecked());
    await user.click(pre);
    expect(await notifications().findByText("Only stable releases are offered")).toBeInTheDocument();
    expect(requests("PATCH", "instance/updates/settings").map((r) => r.body)).toEqual([{ channel: "prerelease" }, { channel: "stable" }]);
  });

  it("says after a rollback that the old version runs again, then why, then what to do", async () => {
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
    const { user } = await renderApp(PATH);
    const card = await head();
    expect(within(card).getByText("40.4.2 to 40.4.3")).toBeInTheDocument();
    expect(card).toHaveTextContent(
      /Rolled back·40\.4\.2 runs again, unchanged.*The new version didn't startUpdate once with the installer, or wait for the next release\.In the install's folder/,
    );
    expect(card.textContent).toContain("curl -fsSL https://kaeso.app/install.sh | sh -s -- --update --version 40.4.3");
    expect(within(card).getByText("Nothing tries 40.4.3 again; a newer release installs as usual")).toBeInTheDocument();
    await user.click(within(card).getByRole("button", { name: "What the updater said" }));
    expect(within(card).getByText("the new gateway reported itself unhealthy")).toBeVisible();
    await user.click(within(card).getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("dialog", { name: "Update to Kaeso 40.4.3?" })).toBeInTheDocument();
  });

  it("says when an update didn't install that the old version runs on, why, and when it tries again", async () => {
    signedIn();
    on(
      "GET",
      "instance/updates",
      available({
        job: updateJob({
          state: "failed",
          step: "downloading",
          reason: "pull_failed",
          detail: "write /var/lib/docker: no space left on device",
          finished_at: "2026-10-15T03:01:00Z",
        }),
      }),
    );
    history();
    const { user } = await renderApp(PATH);
    const card = await head();
    expect(card).toHaveTextContent(
      /Not installed·40\.4\.2 runs on, unchanged.*The new images couldn't be downloadedDocker's disk is full\. Free some space there/,
    );
    expect(within(card).getByText("Tries again by itself tomorrow at 03:00")).toBeInTheDocument();
    expect(card.textContent, "the updater can do it").not.toContain("install.sh");
    expect(within(card).getByText("Not installed").closest(".text-warning-text"), "the old version runs on").not.toBeNull();
    expect(within(card).getByRole("group", { name: "On the server code" })).toHaveTextContent("docker image prune --all");
    expect(within(card).getByRole("button", { name: /^Copy/ })).toBeInTheDocument();
    await user.click(within(card).getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("dialog", { name: "Update to Kaeso 40.4.3?" })).toBeInTheDocument();
  });

  it("promises no update window for how an update ended while an admin installs each release", async () => {
    signedIn();
    const job = (state: "failed" | "rolled_back") => updateJob({ state, step: "downloading", reason: "pull_failed", finished_at: "2026-10-15T03:01:00Z" });
    on("GET", "instance/updates", available({ settings: manualSettings, job: job("rolled_back") }));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("Try again, update once with the installer, or wait for the next release.")).toBeInTheDocument();
    expect(within(await head()).getByText("Waits for you; nothing installs by itself")).toBeInTheDocument();
    on("GET", "instance/updates", available({ settings: manualSettings, job: job("failed") }));
    await refetched();
    expect(await screen.findByText("40.4.2 runs on, unchanged")).toBeInTheDocument();
    expect(within(await head()).getByRole("button", { name: "Try again" })).toHaveClass("material-primary");
    expect(screen.queryByText(/window|Tries again/i)).not.toBeInTheDocument();
  });

  it("promises nothing for how an update ended when nothing installs by itself", async () => {
    signedIn();
    const off = { settings: updateSettings({ check: false, next_auto_update_at: null }), can_apply: false };
    on("GET", "instance/updates", available({ ...off, job: updateJob({ state: "failed", reason: "pull_failed", finished_at: "2026-10-15T03:01:00Z" }) }));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("The new images couldn't be downloaded")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Try again" })).not.toBeInTheDocument();
    expect(within(await head()).getByText("Waits for you; nothing installs by itself")).toBeInTheDocument();
    expect(screen.getByText("In the install's folder")).toBeInTheDocument();
    on("GET", "instance/updates", available({ ...off, job: updateJob({ state: "rolled_back", reason: "unhealthy", finished_at: "2026-10-15T03:01:00Z" }) }));
    await refetched();
    expect(await screen.findByText("Update once with the installer, or wait for the next release.")).toBeInTheDocument();
    expect(screen.queryByText(/Nothing tries/)).not.toBeInTheDocument();
    on("GET", "instance/updates", updates({ job: updateJob({ state: "rolled_back", reason: "unhealthy", finished_at: "2026-10-15T03:01:00Z" }) }));
    await refetched();
    await waitFor(() => expect(screen.queryByText(/Update once/), "no release is offered to update to").not.toBeInTheDocument());
  });

  it("says when the previous version doesn't come back, with the upgrade guide", async () => {
    signedIn();
    on("GET", "instance/updates", updates({ job: updateJob({ state: "rollback_failed", step: "migrating", finished_at: "2026-10-15T12:02:00Z" }) }));
    history();
    await renderApp(PATH);
    const card = within(await head());
    expect(card.getByText("Rollback failed")).toBeInTheDocument();
    expect(card.getByText("The update didn't finish")).toBeInTheDocument();
    expect(card.getByText("The previous version didn't start again; follow the upgrade guide to recover.")).toBeInTheDocument();
    expect(card.getByRole("link", { name: /Upgrade guide/ })).toHaveAttribute("href", "https://docs.kaeso.app/self-hosting/upgrades");
    expect(card.queryByText(/unchanged/)).not.toBeInTheDocument();
  });

  it("hands a gateway that may have migrated the database to a person", async () => {
    signedIn();
    const attention = (reason: string, current: string) =>
      updates({
        current,
        job: updateJob({ state: "needs_attention", step: "migrating", reason, detail: "it went wrong", finished_at: "2026-10-15T12:02:00Z" }),
      });
    on("GET", "instance/updates", attention("migrated", "40.4.3"));
    history();
    await renderApp(PATH);
    expect(within(await head()).getByText("Needs attention")).toBeInTheDocument();
    expect(await head(), "whether Kaeso runs is what one asks first").toHaveTextContent(/Needs attention·40\.4\.\d runs now/);
    expect(within(await head()).getByRole("link", { name: /Upgrade guide/ })).toHaveClass("material-primary");
    expect(screen.getByText("So Kaeso 40.4.2 wasn't started again; follow the upgrade guide.")).toBeInTheDocument();
    expect(screen.queryByText(/unchanged/)).not.toBeInTheDocument();
    on("GET", "instance/updates", attention("state_unwritable", "40.4.2"));
    await refetched();
    expect(await screen.findByText("Kaeso needs someone to look at its containers; the detail below says what happened.")).toBeInTheDocument();
    expect(screen.queryByText(/may have migrated the database/)).not.toBeInTheDocument();
  });

  it.each(["failed", "rolled_back"] as const)("offers the release after one that %s, not that one again", async (state) => {
    signedIn();
    const next = release({ version: "40.4.4" });
    const job = updateJob({ state, reason: "unhealthy", finished_at: "2026-10-15T03:02:00Z" });
    on("GET", "instance/updates", available({ job, latest: next, releases: [next, release()] }));
    history([job]);
    await renderApp(PATH);
    const card = within(await head());
    expect(card.getByText("40.4.2 to 40.4.4")).toBeInTheDocument();
    expect(card.getByRole("button", { name: "Update now" })).toBeInTheDocument();
    expect(card.queryByRole("button", { name: "Try again" })).not.toBeInTheDocument();
    expect(card.getByText(/^Installs by itself/)).toBeInTheDocument();
    expect(card.queryByText(/40\.4\.3: /), "the history has it").not.toBeInTheDocument();
    expect(within(await past()).getByText(/the new version didn't start/)).toBeInTheDocument();
  });

  it("says beside a newer release what somebody still has to see to", async () => {
    signedIn();
    const next = release({ version: "40.4.4" });
    const job = updateJob({ state: "needs_attention", step: "migrating", reason: "migrated", finished_at: "2026-10-15T12:02:00Z" });
    on("GET", "instance/updates", available({ job, latest: next, releases: [next] }));
    history();
    await renderApp(PATH);
    const card = within(await head());
    expect(card.getByText("40.4.2 to 40.4.4")).toBeInTheDocument();
    expect(card.getByText("40.4.3: Needs attention: the new gateway didn't start and may have migrated the database")).toBeInTheDocument();
  });

  it("says that the updater doesn't answer also after an update that went wrong, beside the command that starts it again", async () => {
    signedIn();
    const job = updateJob({ state: "needs_attention", step: "migrating", reason: "migrated", finished_at: "2026-10-15T12:02:00Z" });
    on("GET", "instance/updates", available({ job, can_apply: false, updater: { state: "unreachable", version: null } }));
    history();
    await renderApp(PATH);
    const card = within(await head());
    expect(card.getByText("Needs attention")).toBeInTheDocument();
    expect(card.getByText("The updater doesn't answer")).toBeInTheDocument();
    expect(card.getByText("Start it again, in the install's folder")).toBeInTheDocument();
  });

  it("says what is left when the new version runs but compose.yaml couldn't be written", async () => {
    signedIn();
    on(
      "GET",
      "instance/updates",
      updates({
        current: "40.4.3",
        job: updateJob({
          state: "succeeded",
          step: "online",
          reason: "compose_unwritable",
          detail: "read-only file system",
          finished_at: "2026-10-15T12:02:00Z",
        }),
      }),
    );
    history();
    await renderApp(PATH);
    const card = within(await head());
    expect(card.getByText("One step is left")).toBeInTheDocument();
    expect(card.getByText("The updater couldn't write compose.yaml")).toBeInTheDocument();
    expect(card.getByText("Download the compose.yaml of Kaeso 40.4.3 over the install's.")).toBeInTheDocument();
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
    for (; job < ended.length; job += 1) {
      await refetched();
      expect(await screen.findByText("Up to date")).toBeInTheDocument();
      expect(screen.queryByText(/Rolled back|Not installed|One step is left|Needs attention/)).not.toBeInTheDocument();
    }
  });

  it("sends a major release to the upgrade guide", async () => {
    signedIn();
    const major = release({ version: "41.0.0", major: true });
    on("GET", "instance/updates", available({ manual: "major", can_apply: false, latest: major, releases: [major] }));
    history();
    await renderApp(PATH);
    const card = await head();
    expect(within(card).getByText("A new major version")).toBeInTheDocument();
    expect(within(card).getByText("It can change what your apps rely on. Read the upgrade guide first, then update with the installer.")).toBeInTheDocument();
    expect(within(card).getByText("Then, in the install's folder")).toBeInTheDocument();
    expect(within(card).getByRole("button", { name: "Release notes" })).toBeInTheDocument();
    expect(card.textContent).toContain("curl -fsSL https://kaeso.app/install.sh | sh -s -- --update --version 41.0.0");
    expect(within(card).getByText("Waits for you; it never installs by itself")).toBeInTheDocument();
    expect(within(card).getByRole("link", { name: /Upgrade guide/ })).toHaveAttribute("href", "https://docs.kaeso.app/self-hosting/upgrades");
    expect(screen.queryByRole("button", { name: "Update now" })).not.toBeInTheDocument();
  });

  it("names a release a major version and a pre-release in its notes, and leads to no guide that isn't https", async () => {
    signedIn();
    const major = release({ version: "41.0.0-rc.1", major: true, prerelease: true });
    on(
      "GET",
      "instance/updates",
      available({ manual: "major", can_apply: false, latest: major, releases: [major], upgrade_guide: "http://docs.example.com/upgrades" }),
    );
    history();
    const { user } = await renderApp(PATH);
    expect(within(await head()).queryByRole("link", { name: /Upgrade guide/ })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Release notes" }));
    const sheet = await screen.findByRole("dialog", { name: "Kaeso 41.0.0-rc.1" });
    expect(within(sheet).getByText("Major version")).toBeInTheDocument();
    expect(within(sheet).getByText("Pre-release")).toBeInTheDocument();
  });

  it("says only what a release is about where a command has to be run first, or its points where it has no first paragraph", async () => {
    signedIn();
    const silent = { can_apply: false, updater: { state: "unreachable", version: null } } as const;
    const r = release({ notes: NOTES });
    on("GET", "instance/updates", available({ ...silent, latest: r, releases: [r] }));
    history();
    await renderApp(PATH);
    expect(within(await head()).getByText("You can run a Kaeso of your own.")).toBeInTheDocument();
    expect(within(await head()).queryByText("Set up in the app")).not.toBeInTheDocument();
    on("GET", "instance/updates", available(silent));
    await refetched();
    expect(await within(await head()).findByText("Streams keep their last chunk when a provider closes early.")).toBeInTheDocument();
  });

  it("shows a Helm install the helm upgrade that updates it, never the installer, the updater or a window", async () => {
    signedIn();
    on("GET", "instance/updates", available({ installed_with: "helm", can_apply: false, updater: { state: "not_installed", version: null } }));
    history();
    await renderApp(PATH);
    const card = await head();
    expect(within(card).getByText("With your release's name and namespace")).toBeInTheDocument();
    expect(card.textContent?.replace(/\s+/g, " ")).toContain(
      "helm upgrade kaeso oci://ghcr.io/logicplanes/charts/kaeso --namespace kaeso --version 40.4.3 --reset-then-reuse-values",
    );
    expect(within(card).getByText("Updated with Helm; nothing installs from here")).toBeInTheDocument();
    expect(document.body.textContent).not.toContain("install.sh");
    expect(screen.queryByRole("radiogroup", { name: "How updates install" })).not.toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Releases" })).toBeInTheDocument();
    expect(screen.queryByText("Update window")).not.toBeInTheDocument();
  });

  it("sends a Helm install's major release and manual steps to the upgrade guide, then to Helm", async () => {
    signedIn();
    const major = release({ version: "41.0.0", major: true });
    on("GET", "instance/updates", available({ installed_with: "helm", manual: "major", can_apply: false, latest: major, releases: [major] }));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("It can change what your apps rely on. Read the upgrade guide first, then update with Helm.")).toBeInTheDocument();
    on("GET", "instance/updates", available({ installed_with: "helm", manual: "manual_steps", can_apply: false }));
    await refetched();
    expect(await screen.findByText("A release on the way asks for it. The upgrade guide says which, then update with Helm.")).toBeInTheDocument();
  });

  describe("for an install on somebody's own computer", () => {
    const noUpdater = { can_apply: false, updater: { state: "not_installed", version: null } } as const;
    const posted: Record<string, unknown>[] = [];
    let install: { automatic: boolean } | undefined;

    function inTheApp(automatic: boolean) {
      posted.length = 0;
      install = { automatic };
      Object.defineProperty(window, "kaesoShell", {
        configurable: true,
        value: {
          platform: "macos",
          post: (message: Record<string, unknown>) => {
            posted.push(message);
            if (message.type !== "install") return;
            install = { automatic: message.automatic === true };
            window.dispatchEvent(new CustomEvent("kaeso:shell", { detail: { type: "install", ...install } }));
          },
          get install() {
            return install;
          },
        },
      });
    }
    afterEach(() => {
      Reflect.deleteProperty(window, "kaesoShell");
    });

    it("has the app install the release with Update now, without a word about an updater", async () => {
      inTheApp(false);
      signedIn();
      on("GET", "instance/updates", available(noUpdater));
      history();
      const { user } = await renderApp(PATH);
      const card = await head();
      expect(within(card).getByText("Waits for you; Kaeso restarts for it")).toBeInTheDocument();
      expect(document.body.textContent).not.toMatch(/install\.sh|updater/);
      await user.click(within(card).getByRole("button", { name: "Update now" }));
      expect(posted).toContainEqual({ type: "update-install" });
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
      expect(requests("POST", "instance/updates/apply")).toEqual([]);
    });

    it("chooses there whether the app installs updates by itself, with no window of the updater's", async () => {
      inTheApp(false);
      signedIn();
      on("GET", "instance/updates", available(noUpdater));
      history();
      const { user } = await renderApp(PATH);
      const mode = within(await screen.findByRole("radiogroup", { name: "How updates install" }));
      expect(mode.getByRole("radio", { name: "Manually" })).toBeChecked();
      expect(screen.queryByText("Update window")).not.toBeInTheDocument();
      await user.click(mode.getByRole("radio", { name: "Automatically" }));
      expect(posted).toContainEqual({ type: "install", automatic: true });
      expect(await screen.findByText("The app installs them once it has been in the background for 10 minutes.")).toBeInTheDocument();
      expect(within(await head()).getByText("The app installs it once it has been in the background for 10 minutes")).toBeInTheDocument();
      expect(within(await head()).getByRole("button", { name: "Update now" })).toBeInTheDocument();
      expect(within(screen.getByRole("navigation", { name: "Settings" })).queryByText("New"), "nothing waits for a person").not.toBeInTheDocument();
      await user.click(mode.getByRole("radio", { name: "Manually" }));
      expect(posted).toContainEqual({ type: "install", automatic: false });
      expect(await within(screen.getByRole("navigation", { name: "Settings" })).findByText("New")).toBeInTheDocument();
    });

    it("leads to the guide for a major version and for steps by hand, beside Update now", async () => {
      inTheApp(true);
      signedIn();
      const guide = { upgrade_guide: "https://docs.kaeso.app/self-hosting/upgrades" };
      on("GET", "instance/updates", available({ ...noUpdater, ...guide, manual: "major" }));
      history();
      await renderApp(PATH);
      expect(await screen.findByText("It can change what your apps rely on. Read the upgrade guide first.")).toBeInTheDocument();
      expect(within(await head()).getByRole("link", { name: /Upgrade guide/ })).toBeInTheDocument();
      on("GET", "instance/updates", available({ ...noUpdater, manual: "manual_steps" }));
      await refetched();
      expect(await screen.findByText("A release on the way asks for it. The upgrade guide says which.")).toBeInTheDocument();
      expect(within(await head()).getByText("Waits for you; Kaeso restarts for it"), "the app leaves it to a person").toBeInTheDocument();
      expect(within(await head()).getByRole("button", { name: "Update now" })).toBeInTheDocument();
    });

    it("names the command for a pre-release, which the app doesn't take", async () => {
      inTheApp(true);
      signedIn();
      const next = release({ version: "40.5.0-rc.1", prerelease: true });
      on("GET", "instance/updates", available({ ...noUpdater, latest: next, releases: [next] }));
      history();
      await renderApp(PATH);
      expect((await head()).textContent).toContain("kaeso update --version 40.5.0-rc.1");
      expect(screen.queryByRole("button", { name: "Update now" })).not.toBeInTheDocument();
    });

    it("names the command in a browser, never the installer, and is silent while it is up to date", async () => {
      signedIn();
      on("GET", "instance/updates", available({ ...noUpdater, installed_with: "local" }));
      history();
      await renderApp(PATH);
      const card = await head();
      expect(within(card).getByText("In a terminal, on the computer it runs on")).toBeInTheDocument();
      expect(card.textContent).toContain("kaeso update");
      expect(within(card).getByText("Updated on the computer it runs on; nothing installs from here")).toBeInTheDocument();
      expect(within(card).getByRole("link", { name: /More ways to update it/ })).toHaveAttribute("href", "https://docs.kaeso.app/cli/local#update-it");
      expect(document.body.textContent).not.toMatch(/install\.sh|updater/);
      expect(screen.queryByRole("radiogroup", { name: "How updates install" })).not.toBeInTheDocument();
      expect(screen.getByRole("heading", { name: "Releases" })).toBeInTheDocument();
      on("GET", "instance/updates", updates({ installed_with: "local", updater: noUpdater.updater }));
      await refetched();
      expect(await screen.findByText("Up to date")).toBeInTheDocument();
      expect(document.body.textContent).not.toMatch(/updater/i);
      expect(screen.queryByRole("heading", { name: "Updates so far" })).not.toBeInTheDocument();
      history([updateJob({ state: "succeeded" })]);
      await refetched();
      expect(await screen.findByRole("heading", { name: "Updates so far" }), "from a time it had an updater").toBeInTheDocument();
    });
  });

  it("names manual steps on the way, and releases the updater can't install", async () => {
    signedIn();
    on("GET", "instance/updates", available({ manual: "manual_steps", can_apply: false }));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("A release on the way asks for it. The upgrade guide says which, then update with the installer.")).toBeInTheDocument();
    expect(within(await head()).getByText("Waits for you")).toBeInTheDocument();
    const pre = release({ prerelease: true });
    on("GET", "instance/updates", available({ manual: "not_prepared", can_apply: false, latest: pre, releases: [pre] }));
    await refetched();
    expect(await screen.findByText("The updater can't install this release. Update with the installer.")).toBeInTheDocument();
    expect(within(await head()).getByText("Pre-release")).toBeInTheDocument();
  });

  it.each([
    ["not_installed", "Turn the updater on, in the install's folder", "sh -s -- --updater", "This install has no updater"],
    ["unreachable", "Start it again, in the install's folder", "docker compose up -d --wait", "Installs in the next window once the updater answers"],
    ["outdated", "In the install's folder", "--update --version 40.4.3", "Waits for you"],
  ] as const)("with the updater %s, shows the one command that helps and offers nothing it can't do", async (state, title, command, next) => {
    signedIn();
    on("GET", "instance/updates", available({ can_apply: false, updater: { state, version: null } }));
    history();
    await renderApp(PATH);
    const card = await head();
    expect(within(card).getByText(title)).toBeInTheDocument();
    expect(card.textContent).toContain(command);
    expect(within(card).getByText(next)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Update now" })).not.toBeInTheDocument();
    if (state === "not_installed")
      expect(within(card).getByRole("link", { name: /How the updater works/ })).toHaveAttribute(
        "href",
        "https://docs.kaeso.app/self-hosting/upgrades#the-updater",
      );
    expect(within(card).queryByText("The updater doesn't answer") !== null).toBe(state === "unreachable");
  });

  it("says when the last check failed and why", async () => {
    signedIn();
    const check = {
      last_checked_at: "2026-10-15T11:00:00Z",
      last_success_at: "2026-10-14T18:20:00Z",
      next_check_at: null,
      error: "api.github.com cannot be reached (no connection)",
    };
    on("GET", "instance/updates", updates({ check }));
    history();
    await renderApp(PATH);
    expect(await head()).toHaveTextContent(/The last check failed·api\.github\.com can't be reached: no connection.*by itself\.·Check now/);
    expect(screen.getByText("Up to date when last checked, yesterday at 18:20. Kaeso tries again by itself.")).toBeInTheDocument();
    expect(screen.queryByText("Up to date")).not.toBeInTheDocument();
    on("GET", "instance/updates", updates({ state: "unknown", check: { ...check, last_success_at: null } }));
    await refetched();
    expect(await screen.findByText("Kaeso tries again by itself.")).toBeInTheDocument();
  });

  it("says when it never looked and that checks are off, and still looks once when asked", async () => {
    signedIn();
    const never = { last_checked_at: null, last_success_at: null, next_check_at: null, error: null };
    on("GET", "instance/updates", updates({ state: "unknown", check: never }));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("Not checked yet")).toBeInTheDocument();
    expect(screen.queryByText("Up to date")).not.toBeInTheDocument();
    on("GET", "instance/updates", updates({ state: "unknown", check: never, settings: updateSettings({ check: false }) }));
    await refetched();
    expect(await screen.findByText("Release checks are off in the configuration")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Check now" })).toBeEnabled();
    expect(screen.getByRole("switch", { name: "Pre-releases too" })).toBeEnabled();
  });

  it("leaves a release found before checks were turned off to an admin, with the installer command that updates once", async () => {
    signedIn();
    on("GET", "instance/updates", available({ settings: updateSettings({ check: false, next_auto_update_at: null }) }));
    history();
    await renderApp(PATH);
    const card = await head();
    expect(within(card).getByText("Waits for you; nothing installs by itself")).toBeInTheDocument();
    expect(within(card).getByText("In the install's folder")).toBeInTheDocument();
    const nav = await screen.findByRole("navigation", { name: "Settings" }).catch(() => screen.findByRole("complementary", { name: "Settings" }));
    const link = await within(nav).findByRole("link", { name: /Updates/ });
    await waitFor(() => expect(within(link).getByText("New")).toBeInTheDocument());
  });

  it("says while nothing waits that the updater is off or doesn't answer, but only where updates should install by themselves", async () => {
    signedIn();
    const off = { updater: { state: "not_installed", version: null } } as const;
    on("GET", "instance/updates", updates(off));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("The updater is off; run the installer with --updater to turn it on.")).toBeInTheDocument();
    expect(screen.getByText("Up to date")).toBeInTheDocument();
    on("GET", "instance/updates", updates({ updater: { state: "unreachable", version: null } }));
    await refetched();
    expect(await screen.findByText("The updater doesn't answer; check that its container runs.")).toBeInTheDocument();
    on("GET", "instance/updates", updates({ ...off, settings: manualSettings }));
    await refetched();
    await waitFor(() => expect(within(screen.getByRole("region", { name: "Version" })).queryByText(/updater/i)).not.toBeInTheDocument());
    on("GET", "instance/updates", updates({ updater: { state: "outdated", version: "40.4.0" } }));
    await refetched();
    expect(within(await head()).queryByText(/updater/i), "no release needs a newer one").not.toBeInTheDocument();
  });

  it("opens the running version's notes, and from them What's new with its artwork", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    history();
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Release notes" }));
    expect(within(await screen.findByRole("dialog", { name: "Kaeso 40.4.2" })).getByText("Published 1 Oct 2026")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "What's new" }));
    expect(await screen.findByRole("dialog", { name: /What's new in Kaeso|40\.4\.2/ })).toHaveTextContent(/Continue/);
    expect(screen.queryByRole("dialog", { name: "Kaeso 40.4.2" })).not.toBeInTheDocument();
  });

  it("lists past updates with who started them, coloring only what went wrong", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    history([
      updateJob({ id: "upd_4", to: "40.4.6", state: "running" }),
      updateJob({ id: "upd_3", to: "40.4.5", state: "rollback_failed", reason: "unhealthy", finished_at: "2026-10-15T12:05:00Z" }),
      updateJob({ id: "upd_2", to: "40.4.4", state: "failed", reason: "unverified", started_by: null, finished_at: "2026-10-15T12:04:00Z" }),
      updateJob({ id: "upd_1b", to: "40.4.4", state: "failed", finished_at: "2026-10-15T12:03:30Z" }),
      updateJob({ id: "upd_1", to: "40.4.3", state: "succeeded", step: "online", started_by: null, finished_at: "2026-10-15T12:03:00Z" }),
      updateJob({ id: "upd_0", to: "40.4.1", state: "succeeded", step: "online", started_by: null, automatic: true, finished_at: "2026-10-14T03:03:00Z" }),
      updateJob({ id: "upd_00", to: "40.4.0", state: "succeeded", step: "online", finished_at: "2026-10-14T03:03:00Z" }),
    ]);
    await renderApp(PATH);
    const rows = within(await past()).getAllByRole("listitem");
    expect(rows.map((r) => r.textContent?.replace(/(Today, 12:00|14 Oct).*$/, ""))).toEqual([
      "40.4.6Installing",
      "40.4.5Rollback failed: the new version didn't start",
      "40.4.4Not installed: the release's signatures didn't check out, so nothing was installed",
      "40.4.4Not installed",
      "40.4.3Deleted user",
      "40.4.1Automatically",
      "40.4.0Ada Okafor",
    ]);
    expect(rows[1]?.querySelector(".text-danger-text")).not.toBeNull();
    expect(rows[2]?.querySelector(".text-warning-text")).not.toBeNull();
    expect(rows[5]?.querySelector(".text-danger-text, .text-warning-text, .text-success-text")).toBeNull();
  });

  it("opens the notes the console has beside the page, and an older version's release page in a new tab", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    history([
      updateJob({ id: "upd_1", to: "40.4.2", state: "succeeded", step: "online" }),
      updateJob({ id: "upd_0", to: "40.4.1", state: "succeeded", step: "online" }),
    ]);
    const { user } = await renderApp(PATH);
    const old = within(await past()).getByRole("link", { name: /^40\.4\.1.*\(opens in a new tab\)$/ });
    expect(old).toHaveAttribute("href", "https://github.com/logicplanes/kaeso/releases/tag/v40.4.1");
    expect(old).toHaveAttribute("target", "_blank");
    await user.click(within(await past()).getByRole("button", { name: /^40\.4\.2/ }));
    expect(await screen.findByRole("dialog", { name: "Kaeso 40.4.2" })).toBeInTheDocument();
  });

  it("loads older updates on request", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    on("GET", "instance/updates/jobs", ({ query }: { query: URLSearchParams }) =>
      query.get("after") === "cur_2"
        ? page([updateJob({ id: "upd_01k7a3f8m2xq4v9c5r6t8w0yz3", to: "40.4.1", state: "succeeded", step: "online" })])
        : page([updateJob({ state: "succeeded", step: "online" })], "cur_2"),
    );
    const { user } = await renderApp(PATH);
    expect(await within(await past()).findByText("40.4.3")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Load more" }));
    expect(await within(await past()).findByText("40.4.1")).toBeInTheDocument();
    expect(within(await past()).getByRole("link", { name: /^40\.4\.1/ })).toHaveFocus();
    expect(screen.queryByRole("button", { name: "Load more" })).not.toBeInTheDocument();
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

  it("says when the update status couldn't load", async () => {
    signedIn();
    on("GET", "instance/updates", apiError(429, "rate_limited", "Too many requests; try again in a minute."));
    history();
    await renderApp(PATH);
    expect(await screen.findByText("The update status couldn't load")).toBeInTheDocument();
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
    expect(await screen.findByText("Installs by itself tomorrow at 03:00")).toBeInTheDocument();
    const nav = await screen.findByRole("navigation", { name: "Settings" }).catch(() => screen.findByRole("complementary", { name: "Settings" }));
    const link = await within(nav).findByRole("link", { name: /Updates/ });
    expect(within(link).queryByText("New")).not.toBeInTheDocument();
  });

  it("draws what stands under the history only once the history and both switches are in", async () => {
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
    expect(await screen.findByRole("heading", { name: "Updates so far" })).toBeInTheDocument();
    expect(requests("GET", "instance/usage-report")).toHaveLength(1);
    expect(requests("GET", "instance/feedback")).toHaveLength(1);
    jobs.answer();
    expect(await screen.findByText("No updates yet")).toBeInTheDocument();
    expect(heading("For Kaeso's maintainers")).not.toBeInTheDocument();
    report.answer();
    expect(await screen.findByRole("heading", { name: "For Kaeso's maintainers" })).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Anonymous usage report" })).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Feedback from the console" })).toBeInTheDocument();
  });

  it("shows the usage report exactly as it would be sent, and withdraws as easily as it agreed", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    history();
    on("PATCH", "instance/usage-report", usageReport({ enabled: false, sending: false, next_at: null }));
    const { user } = await renderApp(PATH);
    expect(await screen.findByText(/^Next 16 Oct 2026/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "See what it says" }));
    const sheet = await screen.findByRole("dialog", { name: "Anonymous usage report" });
    expect(within(sheet).getByText("What Kaeso sends update.kaeso.app next")).toBeInTheDocument();
    expect(sheet).toHaveTextContent('"schema": 2');
    expect(sheet).toHaveTextContent('"deploy": "compose"');
    expect(sheet).not.toHaveTextContent(/install id|"install/i);
    expect(sheet).toHaveTextContent(/Next16 Oct 2026.*Last sentNot yet/);
    expect(within(sheet).getByRole("link", { name: /What's sent/ })).toHaveAttribute("href", "https://docs.kaeso.app/self-hosting/usage-report");
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    const toggle = screen.getByRole("switch", { name: "Anonymous usage report" });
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
    const toggle = screen.getByRole("switch", { name: "Anonymous usage report" });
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
    const toggle = screen.getByRole("switch", { name: "Anonymous usage report" });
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
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("The last report wasn't taken: mirror.example.com answered 404")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "See what it says" }));
    const sheet = await screen.findByRole("dialog", { name: "Anonymous usage report" });
    expect(within(sheet).getByText("What Kaeso sends mirror.example.com next")).toBeInTheDocument();
    expect(within(sheet).getByText(/^14 Oct 2026/)).toBeInTheDocument();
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
    const toggle = screen.getByRole("switch", { name: "Anonymous usage report" });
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

  it("names no next report in the sheet while none is sent", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    history();
    on("GET", "instance/usage-report", usageReport({ sending: false, enabled: false, next_at: null }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "See what it says" }));
    const sheet = await screen.findByRole("dialog", { name: "Anonymous usage report" });
    expect(within(sheet).getByText("Last sent")).toBeInTheDocument();
    expect(within(sheet).queryByText("Next")).not.toBeInTheDocument();
  });

  it("says how often the report goes out before the first is planned", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    history();
    on("GET", "instance/usage-report", usageReport({ next_at: null, last_sent_at: "2026-10-14T12:20:00Z" }));
    await renderApp(PATH);
    expect(await screen.findByText(/^Once a day, after a release check; never names, addresses or content\./)).toBeInTheDocument();
    expect(screen.queryByText(/wasn't taken/)).not.toBeInTheDocument();
  });

  it("says when the usage report can't load", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    history();
    on("GET", "instance/usage-report", apiError(500, "internal", "Something went wrong."));
    await renderApp(PATH);
    expect(await screen.findByText("The usage report couldn't load")).toBeInTheDocument();
    await screen.findByRole("switch", { name: "Feedback from the console" });
    await new Promise((done) => setTimeout(done, 100));
    expect(screen.getByText("The usage report couldn't load"), "it stays, and nothing asks over and over").toBeInTheDocument();
    expect(requests("GET", "instance/usage-report").length).toBeLessThan(5);
  });

  it("turns announcements off for everyone, and says what else stops them", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    on("GET", "instance/updates/jobs", page([]));
    const view = (enabled: boolean, stopped_by: string | null = null) => ({ enabled, shown: enabled && !stopped_by, stopped_by });
    on("GET", "instance/announcements", view(true));
    on("PATCH", "instance/announcements", view(false));
    const { user } = await renderApp(PATH);
    const announcements = await screen.findByRole("switch", { name: "Announcements from Kaeso" });
    expect(announcements).toBeChecked();
    expect(screen.getByText("Each person sees news once, when they open Kaeso.")).toBeInTheDocument();
    on("GET", "instance/announcements", view(false));
    await user.click(announcements);
    expect(await screen.findByText("Nobody sees any, and none are fetched.")).toBeInTheDocument();
    expect(requests("PATCH", "instance/announcements").map((r) => r.body)).toEqual([{ enabled: false }]);
    for (const [by, says] of [
      ["config", "Off in the gateway's configuration (KAESO_ANNOUNCEMENTS)."],
      ["update_checks", "Off while release checks are off in the configuration."],
      ["release_server", "Off: the release list comes from GitHub, which has none."],
      ["demo", "Off on a demo install."],
    ] as const) {
      on("GET", "instance/announcements", view(true, by));
      await act(() => queryClient.invalidateQueries({ queryKey: ["instance", "announcements"] }));
      expect((await screen.findAllByText(says)).length, by).toBeGreaterThan(0);
      const off = screen.getByRole("switch", { name: "Announcements from Kaeso" });
      expect(off).not.toBeChecked();
      expect(off).toHaveAttribute("aria-disabled", "true");
    }
  });

  it("turns announcements on again", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    on("GET", "instance/updates/jobs", page([]));
    on("GET", "instance/announcements", { enabled: false, shown: false, stopped_by: null });
    on("PATCH", "instance/announcements", { enabled: true, shown: true, stopped_by: null });
    const { user } = await renderApp(PATH);
    const off = await screen.findByRole("switch", { name: "Announcements from Kaeso" });
    expect(off).not.toBeChecked();
    await user.click(off);
    expect(await notifications().findByText("People see announcements from Kaeso again")).toBeInTheDocument();
    expect(requests("PATCH", "instance/announcements").map((r) => r.body)).toEqual([{ enabled: true }]);
  });

  it("shows the version and its settings though the switch for announcements can't load", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    on("GET", "instance/updates/jobs", page([]));
    on("GET", "instance/announcements", apiError(500, "internal", "Something went wrong."));
    await renderApp(PATH);
    expect(await screen.findByText("The switch for announcements couldn't load")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "How and when" })).toBeInTheDocument();
  });

  it("says when the feedback settings can't load, and keeps the usage report's switch", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    history();
    on("GET", "instance/feedback", apiError(500, "internal", "Something went wrong."));
    await renderApp(PATH);
    expect(await screen.findByText("The feedback settings couldn't load")).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Anonymous usage report" })).toBeInTheDocument();
  });
});
