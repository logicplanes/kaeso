import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { ALL_ORG_RIGHTS, ORG, membership, signedIn, whoAmI } from "~/test/fixtures";
import { OTHER_USER, member, notifications, paged } from "~/test/fixtures/org";
import { projectData, projectMember, projectPath } from "~/test/fixtures/project";
import { auditEvent } from "~/test/fixtures/shell";
import { apiError, on, requests } from "~/test/network";
import { showExportProgress } from "~/shell/export-job";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";

const ORG_LOG = "orgs/:org/audit-log";
const PATH = `/settings/orgs/${ORG}/audit-log`;
const values = (v: object) => v as Record<string, never>;
const logQuery = () => requests("GET", ORG_LOG).map((r) => Object.fromEntries(r.query));

const grace = member({ user: { id: OTHER_USER, name: "Grace Hopper", email: "grace@example.com" } });
const created = auditEvent({ target_kind: "user", target_id: OTHER_USER });
const old = auditEvent({
  id: "evt_old",
  action: "org.updated",
  at: "2024-03-02T10:00:00Z",
  actor: { kind: "system" },
  target_kind: null,
  target_id: null,
  ip: null,
  user_agent: null,
  request_id: null,
});

function orgLog(events = [created, old], rights: string[] = ALL_ORG_RIGHTS) {
  signedIn({ session: whoAmI({ memberships: [membership({ rights })] }) });
  on("GET", "orgs/:org/members", paged([member(), grace]));
  on("GET", "orgs/:org/credentials", { data: [] });
  on("GET", "orgs/:org/platform-keys", paged([]));
  on("GET", ORG_LOG, paged(events));
}

const table = () => screen.findByRole("grid", { name: "Audit log" });

function installPicker() {
  const picker = vi.fn(async () => ({
    name: "audit.jsonl",
    createWritable: async () => new WritableStream<Uint8Array>(),
    remove: async () => undefined,
  }));
  Object.defineProperty(window, "showSaveFilePicker", { value: picker, configurable: true, writable: true });
}

function streamedExport() {
  let controller: ReadableStreamDefaultController<Uint8Array> | undefined;
  const body = new ReadableStream<Uint8Array>({
    start(c) {
      controller = c;
    },
  });
  on("GET", `${ORG_LOG}/export`, () => new Response(body, { status: 200, headers: { "content-type": "application/x-ndjson" } }));
  return {
    push: (bytes: number) => controller?.enqueue(new Uint8Array(bytes)),
    end: () => controller?.close(),
  };
}

afterEach(async () => {
  await waitFor(() => expect(showExportProgress()).toBe(false));
  Reflect.deleteProperty(window, "showSaveFilePicker");
});

const COLUMNS = /^144px 168px minmax\(200px, 1fr\) minmax\(168px, 1fr\)/;

describe("AuditLog", () => {
  it("lists events with their time, actor, action, target and client", async () => {
    orgLog();
    await renderApp(PATH);

    const rows = within(await table())
      .getAllByRole("row")
      .slice(1);
    expect(rows).toHaveLength(2);
    const [first, second] = rows as [HTMLElement, HTMLElement];
    expect(first.querySelector("time")).toHaveAttribute("datetime", created.at);
    expect(first).toHaveTextContent("Ada Okafor (you)");
    expect(first).toHaveTextContent("key.created");
    expect(await within(first).findByRole("link", { name: "Grace Hopper" })).toHaveAttribute("href", `/settings/orgs/${ORG}/members?member=${OTHER_USER}`);
    expect(first).toHaveTextContent("203.0.113.7");
    expect(first).toHaveTextContent("Mozilla/5.0");
    expect(second).toHaveTextContent("2024");
    expect(second).toHaveTextContent("System");
    expect(second).toHaveTextContent("None");
    expect(logQuery()).toEqual([{ limit: "100" }]);
  });

  it("names actions and targets in words, and says the times' zone", async () => {
    const createdKey = auditEvent({ id: "evt_key", action: "key.create", target_kind: "key", target_id: "key_web", after: values({ name: "checkout-web" }) });
    const archived = auditEvent({ id: "evt_arch", action: "key.archive", target_kind: "key", target_id: "key_web", after: null, before: null });
    const sso = auditEvent({ id: "evt_sso", action: "security.sso_delete", target_kind: "org", target_id: ORG, after: null, before: null });
    orgLog([sso, archived, createdKey]);
    on("GET", `${ORG_LOG}/:event`, sso);
    const { user } = await renderApp(PATH);

    const grid = await table();
    expect(
      within(grid)
        .getAllByRole("columnheader")
        .map((h) => h.textContent),
    ).toContain("Time (UTC)");
    const rows = within(grid).getAllByRole("row").slice(1);
    expect(rows.map((r) => r.textContent)).toEqual([
      expect.stringContaining("Single sign-on disconnected"),
      expect.stringContaining("Key archived"),
      expect.stringContaining("Key created"),
    ]);
    expect(rows[1]).toHaveTextContent("checkout-web");
    expect(rows[1]).not.toHaveTextContent("key_web");
    expect(grid).not.toHaveTextContent("security.sso_delete");

    await user.click(rows[0] as HTMLElement);
    const sheet = await screen.findByRole("dialog", { name: "Single sign-on disconnected" });
    expect(sheet).toHaveTextContent("security.sso_delete");
    expect(await within(sheet).findByText(/ UTC$/)).toBeInTheDocument();
    expect(within(sheet).getByText("No before or after values are kept for this kind of change.")).toBeInTheDocument();
  });

  it("names the device something was done on, with what it sent of itself in the details", async () => {
    const phone = "Kaeso/1.0 (iPhone; iOS 27.0; iPhone 18 Pro)";
    const ended = auditEvent({ id: "evt_end", action: "user.sessions_revoke", target_kind: "user", target_id: OTHER_USER, user_agent: phone });
    orgLog([ended]);
    on("GET", `${ORG_LOG}/:event`, ended);
    const { user } = await renderApp(PATH);
    const row = within(await table()).getAllByRole("row")[1] as HTMLElement;
    expect(row).toHaveTextContent("Sessions ended");
    expect(row).toHaveTextContent("iPhone 18 Pro");
    expect(row).not.toHaveTextContent(phone);
    await user.click(row);
    expect(await screen.findByRole("dialog", { name: "Sessions ended" })).toHaveTextContent(`iPhone 18 Pro${phone}`);
  });

  it("names no device by a model that can't be one, as Sessions does", async () => {
    const odd = `Kaeso/1.0 (iPhone; iOS 27.0; iPhone ${"9".repeat(200)})`;
    orgLog([auditEvent({ id: "evt_end", action: "user.sessions_revoke", target_kind: "user", target_id: OTHER_USER, user_agent: odd })]);
    await renderApp(PATH);
    const row = within(await table()).getAllByRole("row")[1] as HTMLElement;
    expect(row).toHaveTextContent("Kaeso for iPhone");
    expect(row).not.toHaveTextContent("999");
  });

  it("gives what was done and to what an equal share of the room the other columns leave", async () => {
    orgLog([
      auditEvent({ id: "evt_assign", action: "credential.assign", target_kind: "credential", target_id: "cred_openai" }),
      auditEvent({ id: "evt_key", action: "key.create", target_kind: "key", target_id: "key_web" }),
    ]);
    await renderApp(PATH);

    const grid = await table();
    await within(grid).findByText("Provider key assigned to projects");
    expect((within(grid).getAllByRole("row")[0] as HTMLElement).style.gridTemplateColumns).toMatch(COLUMNS);
  });

  it("keeps a two-digit day's time whole in every language, and shows an earlier year's event by its date", async () => {
    vi.setSystemTime(new Date("2026-12-06T12:00:00Z"));
    try {
      const late = auditEvent({ id: "evt_late", action: "key.create", at: "2026-09-28T23:58:00Z", target_kind: "key", target_id: "key_web" });
      for (const [locale, width, time] of [
        ["en", "144px", "28 Sep, 23:58"],
        ["de", "168px", "28. Sept., 23:58"],
        ["zh-CN", "152px", "9月28日 23:58"],
      ] as const) {
        orgLog([late, old]);
        const { unmount } = await renderApp(PATH, { locale });
        const grid = await screen.findByRole("grid");
        const rows = within(grid).getAllByRole("row");
        expect((rows[0] as HTMLElement).style.gridTemplateColumns.split(" ")[0]).toBe(width);
        expect(rows[1]?.querySelector("time")?.textContent).toBe(time);
        expect(rows[2]?.querySelector("time")?.textContent).not.toMatch(/10:00/);
        expect(rows[2]?.querySelector("time")?.textContent).toMatch(/2024/);
        unmount();
      }
    } finally {
      vi.useRealTimers();
    }
  });

  it("keeps its columns' widths while rows arrive and whatever they say", async () => {
    orgLog([]);
    let answer: (value: unknown) => void = () => undefined;
    const late = new Promise((resolve) => (answer = resolve));
    on("GET", ORG_LOG, () => late);
    const drawn = renderApp(PATH);
    const header = () => (within(screen.getByRole("grid")).getAllByRole("row")[0] as HTMLElement).style.gridTemplateColumns;
    await waitFor(() => expect(header()).toMatch(COLUMNS));
    answer(paged([auditEvent({ id: "evt_key", action: "key.create", target_kind: "key", target_id: "key_web" })]));
    await drawn;
    await within(await table()).findByText("Key created");
    expect(header()).toMatch(COLUMNS);
  });

  it("on a phone, lists events by day with what happened, who did it and when", async () => {
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: query === "(max-width: 639px)",
      media: query,
      addEventListener() {},
      removeEventListener() {},
      addListener() {},
      removeListener() {},
    }));
    try {
      vi.setSystemTime(new Date("2026-10-15T12:00:00Z"));
      orgLog([
        auditEvent({ id: "evt_today", action: "key.create", at: "2026-10-15T00:05:00Z", target_kind: "key", target_id: "key_web" }),
        auditEvent({ id: "evt_jan", action: "key.archive", at: "2026-01-01T09:00:00Z" }),
        auditEvent({ id: "evt_old", action: "key.create", at: "2024-03-02T10:00:00Z", target_kind: "key", target_id: "key_web" }),
      ]);
      await renderApp(PATH);
      const rows = within(await table()).getAllByRole("row");
      expect(rows).toHaveLength(6);
      expect([rows[0], rows[2], rows[4]].map((r) => r?.textContent)).toEqual([
        expect.stringContaining("15 Oct 2026"),
        expect.stringContaining("1 Jan 2026"),
        expect.stringContaining("2 Mar 2024"),
      ]);
      expect(rows[1]).toHaveTextContent("Key created");
      expect(rows[1]).toHaveTextContent("Ada Okafor (you) · key_web");
      expect([rows[1], rows[3], rows[5]].map((r) => r?.querySelector("time")?.textContent)).toEqual(["00:05", "09:00", "10:00"]);
    } finally {
      vi.unstubAllGlobals();
      vi.useRealTimers();
    }
  });

  it("on a phone, heads each day in the reader's language and opens an event from its row", async () => {
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: query === "(max-width: 639px)",
      media: query,
      addEventListener() {},
      removeEventListener() {},
      addListener() {},
      removeListener() {},
    }));
    try {
      vi.setSystemTime(new Date("2026-10-15T12:00:00Z"));
      orgLog([
        auditEvent({ id: "evt_today", action: "key.create", at: "2026-10-15T00:05:00Z", target_kind: "key", target_id: "key_web" }),
        auditEvent({ id: "evt_old", action: "key.create", at: "2025-12-28T10:00:00Z", target_kind: "key", target_id: "key_web" }),
      ]);
      const { router } = await renderApp(PATH, { locale: "zh-CN" });
      const rows = within(await screen.findByRole("grid")).getAllByRole("row");
      expect(rows[2]).toHaveTextContent("2025年12月28日");
      fireEvent.click(within(rows[3] as HTMLElement).getByRole("gridcell"));
      await waitFor(() => expect(router.state.location.search).toMatchObject({ event: "evt_old" }));
    } finally {
      vi.unstubAllGlobals();
      vi.useRealTimers();
    }
  });

  it("shows each actor's picture, or their initial without one", async () => {
    const pictured = member({ user: { id: OTHER_USER, name: "Grace Hopper", email: "grace@example.com", avatar_url: "/avatars/grace.webp" } });
    signedIn({ session: whoAmI({ user: { ...whoAmI().user, avatar_url: "/avatars/ada.webp" }, memberships: [membership({ rights: ALL_ORG_RIGHTS })] }) });
    on("GET", "orgs/:org/members", paged([member(), pictured]));
    on("GET", "orgs/:org/credentials", { data: [] });
    on("GET", "orgs/:org/platform-keys", paged([]));
    on("GET", ORG_LOG, paged([created, auditEvent({ id: "evt_grace", actor: { kind: "user", id: OTHER_USER }, ip: "198.51.100.2" }), old]));
    const { user } = await renderApp(PATH);

    const rows = within(await table())
      .getAllByRole("row")
      .slice(1);
    expect(rows[0]?.querySelector('img[src="/avatars/ada.webp"]')).not.toBeNull();
    await waitFor(() => expect(rows[1]?.querySelector('img[src="/avatars/grace.webp"]')).not.toBeNull());
    expect(rows[2]?.querySelector("img")).toBeNull();

    await user.click(screen.getByRole("combobox", { name: "Actor" }));
    const option = await screen.findByRole("option", { name: /Grace Hopper/ });
    expect(option.querySelector('img[src="/avatars/grace.webp"]')).not.toBeNull();
  });

  it("shows the initial for an actor without a picture", async () => {
    orgLog();
    const { user } = await renderApp(PATH);

    const rows = within(await table())
      .getAllByRole("row")
      .slice(1);
    expect(within(rows[0] as HTMLElement).getByText("A")).toBeInTheDocument();
    expect((await table()).querySelector("img")).toBeNull();

    await user.click(screen.getByRole("combobox", { name: "Actor" }));
    const option = await screen.findByRole("option", { name: /Grace Hopper/ });
    expect(within(option).getByText("G")).toBeInTheDocument();
    expect(option.querySelector("img")).toBeNull();
  });

  it("marks what acts by itself with an icon, never with a letter as if it were a person", async () => {
    orgLog([auditEvent({ id: "evt_system", actor: { kind: "system" } })]);
    await renderApp(PATH);
    const actor = (await within(await table()).findByText("System")).parentElement;
    expect(actor?.querySelector("svg")).not.toBeNull();
    expect(actor).toHaveTextContent(/^System$/);
  });

  it("shows the person behind an agent with the agent's avatar and filters by agents", async () => {
    const byAgent = auditEvent({
      id: "evt_agent",
      action: "project.create",
      actor: { kind: "agent", id: OTHER_USER, agent: { id: "agt_release", name: "Release helper", model: "gpt" } },
    });
    orgLog([byAgent]);
    on("GET", "orgs/:org/audit-log/:event", byAgent);
    const { user, router } = await renderApp(PATH);
    const row = () =>
      within(screen.getByRole("grid", { name: "Audit log" }))
        .getAllByRole("row")
        .slice(1)[0] as HTMLElement;
    await table();
    await waitFor(() => expect(within(row()).getByText("Grace Hopper")).toBeInTheDocument());
    expect(within(row()).getByText("Grace Hopper · via Release helper (GPT)")).toBeInTheDocument();
    expect(row().querySelector("[data-agent-badge]")).not.toBeNull();
    await user.click(screen.getByRole("button", { name: "Agents" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ by_agents: true }));
    await waitFor(() => expect(logQuery()).toContainEqual(expect.objectContaining({ by_agents: "true" })));
    await user.click(row());
    expect(await within(await screen.findByRole("dialog")).findByText("Grace Hopper · via Release helper (GPT)")).toBeInTheDocument();
  });

  it("attributes CLI changes to the user and agent without model text", async () => {
    const event = auditEvent({ id: "evt_cli", actor: { kind: "agent", id: OTHER_USER, agent: { id: "agt_cli", name: "Kaeso CLI", model: "unknown" } } });
    orgLog([event]);
    on("GET", "orgs/:org/audit-log/:event", event);
    const { user } = await renderApp(PATH);
    await user.click(await within(await table()).findByText("Grace Hopper · via Kaeso CLI"));
    expect(await within(await screen.findByRole("dialog")).findByText("Grace Hopper · via Kaeso CLI")).toBeInTheDocument();
  });

  it("names an agent that is gone and turns the agents filter off again", async () => {
    orgLog([auditEvent({ id: "evt_gone", actor: { kind: "agent", id: OTHER_USER, agent: { id: "agt_gone", name: null, model: null } } })]);
    const { user, router } = await renderApp(`${PATH}?by_agents=true`);
    expect(await within(await table()).findByText("Grace Hopper · via Deleted agent")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Agents" }));
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("by_agents"));
  });

  it("says when there are no events yet", async () => {
    orgLog([]);
    await renderApp(PATH);
    expect(await screen.findByText("No events yet")).toBeInTheDocument();
    expect(screen.getByText("Every change is recorded here.")).toBeInTheDocument();
  });

  it("filters by actor, action, target and days in the URL", async () => {
    orgLog([]);
    const { user, router } = await renderApp(`${PATH}?from=2026-10-01&to=2026-10-03`);

    expect(await screen.findByText("No events match these filters")).toBeInTheDocument();
    expect(screen.getByText("Remove a filter or widen the days.")).toBeInTheDocument();
    expect(logQuery()).toContainEqual({ from: "2026-10-01T00:00:00.000Z", to: "2026-10-04T00:00:00.000Z", limit: "100" });

    await user.click(screen.getByRole("combobox", { name: "Actor" }));
    await user.click(await screen.findByRole("option", { name: /Grace Hopper/ }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ actor: OTHER_USER }));

    await user.type(screen.getByRole("combobox", { name: "Action" }), "Key created");
    await user.click(await screen.findByRole("option", { name: /^Key created(?! for)/ }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ actor: OTHER_USER, action: "key.create" }));

    const target = screen.getByRole("searchbox", { name: "Target id" });
    await user.type(target, "  key_web {Enter}");
    await waitFor(() => expect(router.state.location.search).toMatchObject({ target: "key_web" }));
    await waitFor(() => expect(logQuery()).toContainEqual(expect.objectContaining({ actor: OTHER_USER, action: "key.create", target: "key_web" })));

    await user.clear(target);
    await user.tab();
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("target"));

    await user.click(screen.getByRole("button", { description: "Days" }));
    await user.click(within(await screen.findByRole("dialog", { name: "Choose a date range" })).getByRole("option", { name: "Today" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ from: expect.stringMatching(/^\d{4}-\d{2}-\d{2}$/) }));
    const { from, to } = router.state.location.search as { from: string; to: string };
    expect(to).toBe(from);

    const days = screen.getByRole("button", { description: "Days" }).parentElement ?? document.body;
    await user.click(within(days).getByRole("button", { name: "Clear" }));
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("from"));
    expect(router.state.location.search).not.toHaveProperty("to");
    expect(screen.getByRole("button", { name: "Any day", description: "Days" })).toHaveFocus();
  });

  it("reads the picked days, and today, in the install's time zone", async () => {
    vi.setSystemTime(new Date("2026-10-14T20:00:00Z"));
    onTestFinished(() => void vi.useRealTimers());
    orgLog([]);
    signedIn({ session: whoAmI({ timezone: "Asia/Tokyo", memberships: [membership({ rights: ALL_ORG_RIGHTS })] }) });
    const { user, router } = await renderApp(`${PATH}?from=2026-10-01&to=2026-10-03`);

    expect(await screen.findByText("No events match these filters")).toBeInTheDocument();
    expect(logQuery()).toContainEqual({ from: "2026-09-30T15:00:00.000Z", to: "2026-10-03T15:00:00.000Z", limit: "100" });
    await user.click(screen.getByRole("button", { description: "Days" }));
    await user.click(within(await screen.findByRole("dialog", { name: "Choose a date range" })).getByRole("option", { name: "Today" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ from: "2026-10-15", to: "2026-10-15" }));
    await waitFor(() => expect(logQuery()).toContainEqual({ from: "2026-10-14T15:00:00.000Z", to: "2026-10-15T15:00:00.000Z", limit: "100" }));
  });

  it("on a phone, keeps the filters behind one button and names those set under the bar, so a narrowed log doesn't look empty", async () => {
    asPhone();
    orgLog([]);
    const { user, router } = await renderApp(`${PATH}?actor=${OTHER_USER}&action=key.create&by_agents=true&from=2026-10-01&to=2026-10-07`);
    expect(await screen.findByText("No events match these filters")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Filters, 4 set" })).toBeInTheDocument();
    const bar = screen.getByRole("toolbar", { name: "Filter the audit log" });
    for (const text of ["Grace Hopper", "Key created", "1 Oct – 7 Oct"]) await waitFor(() => expect(bar).toHaveTextContent(text));
    await user.click(screen.getByRole("button", { name: "Filters, 4 set" }));
    const sheet = await screen.findByRole("dialog", { name: "Filters" });
    expect(within(sheet).getByRole("button", { name: "Agents" })).toHaveAttribute("aria-pressed", "true");
    await user.keyboard("{Escape}");
    for (const name of ["Actor", "Action", "Agents", "Days"]) await user.click(await screen.findByRole("button", { name: `Remove the ${name} filter` }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
    expect(screen.getByRole("button", { name: "Filters" })).toBeInTheDocument();
  });

  it("keeps the filters narrow enough for one line on a tablet, sharing a row where there is less room", async () => {
    orgLog();
    await renderApp(PATH);
    await table();
    const filters = screen.getByRole("toolbar", { name: "Filter the audit log" });
    for (const name of ["Actor", "Action", "Target id"]) {
      const field = within(filters)
        .getByRole(name === "Target id" ? "searchbox" : "combobox", { name })
        .closest("div.flex-1");
      expect(field).toHaveClass("basis-140", "min-w-0", name === "Target id" ? "sm:w-140" : "sm:w-160", "sm:flex-none");
    }
  });

  it("loads the next page of events", async () => {
    orgLog();
    on("GET", ORG_LOG, ({ query }: { query: URLSearchParams }) =>
      query.get("after") === "cur_2" ? paged([auditEvent({ id: "evt_3", action: "project.created" })]) : paged([created], "cur_2"),
    );
    const { user } = await renderApp(PATH);

    await table();
    await user.click(screen.getByRole("button", { name: "Load more" }));
    expect(await screen.findByText("project.created")).toBeInTheDocument();
    expect(logQuery()).toContainEqual({ limit: "100", after: "cur_2" });
  });

  it("on a phone, names the agent that acted and loads the next page of events", async () => {
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: query === "(max-width: 639px)",
      media: query,
      addEventListener() {},
      removeEventListener() {},
      addListener() {},
      removeListener() {},
    }));
    try {
      orgLog();
      const byAgent = auditEvent({
        id: "evt_cli",
        target_kind: null,
        target_id: null,
        actor: { kind: "agent", id: OTHER_USER, agent: { id: "agt_cli", name: "Kaeso CLI", model: "unknown" } },
      });
      on("GET", ORG_LOG, ({ query }: { query: URLSearchParams }) =>
        query.get("after") === "cur_2" ? paged([auditEvent({ id: "evt_3", action: "project.created" })]) : paged([byAgent], "cur_2"),
      );
      const { user } = await renderApp(PATH);
      expect(await within(await table()).findByText("Grace Hopper · via Kaeso CLI")).toBeInTheDocument();
      expect((await table()).querySelector("[data-agent-badge]")).not.toBeNull();
      await user.click(screen.getByRole("button", { name: "Load more" }));
      expect(await screen.findByText("project.created")).toBeInTheDocument();
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("says when the audit log couldn't load", async () => {
    orgLog();
    on("GET", ORG_LOG, apiError(403, "permission_denied", "You can't read the audit log."));
    const { user } = await renderApp(PATH);
    expect((await notifications().findAllByText("You can't read the audit log.")).length).toBeGreaterThan(0);
    await user.click(within(await table()).getByRole("button", { name: "Try again" }));
    // The route's loader asked quietly first, then the page as it opened, then Try again.
    await waitFor(() => expect(logQuery()).toHaveLength(3));
  });

  it("opens an event with its details, rights change and diff", async () => {
    const changed = auditEvent({
      id: "evt_role",
      action: "member.rights_updated",
      target_kind: "user",
      target_id: OTHER_USER,
      before: values({ role: { name: "Member" }, rights: ["org.view"] }),
      after: values({ role: { name: "Admin" }, rights: ["org.view", "members.invite"] }),
    });
    orgLog([changed]);
    on("GET", `${ORG_LOG}/:event`, changed);
    const { user, router } = await renderApp(PATH);

    await user.click(within(await table()).getByText("member.rights_updated"));
    await waitFor(() => expect(router.state.location.search).toEqual({ event: "evt_role" }));
    const sheet = await screen.findByRole("dialog", { name: "member.rights_updated" });
    expect(await within(sheet).findByText("Member → Admin: + Invite members")).toBeInTheDocument();
    expect(within(sheet).getByText("Ada Okafor (you)")).toBeInTheDocument();
    expect(within(sheet).getByRole("link", { name: "Grace Hopper" })).toBeInTheDocument();
    expect(within(sheet).getByRole("button", { name: OTHER_USER })).toBeInTheDocument();
    expect(within(sheet).getByRole("button", { name: "req_123" })).toBeInTheDocument();
    expect(within(sheet).getByText("203.0.113.7")).toBeInTheDocument();
    const diff = within(sheet).getByRole("group", { name: "Before → after" });
    expect(within(sheet).getByText("3 lines added, 2 removed")).toBeInTheDocument();
    expect([...diff.querySelectorAll("[data-diff=added]")].map((row) => row.textContent?.replace(/\s+/g, " ").trim())).toEqual([
      '+Added "org.view",',
      '+Added "members.invite"',
      '+Added "name": "Admin"',
    ]);
    expect([...diff.querySelectorAll("[data-diff-change]")].map((m) => m.textContent)).toEqual([",", "Member", "Admin"]);
    expect(requests("GET", `${ORG_LOG}/:event`).map((r) => r.params.event)).toEqual(["evt_role"]);

    await user.click(within(sheet).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
  });

  it("shows the values an event created", async () => {
    const added = auditEvent({ id: "evt_add", action: "project.created", target_kind: "project", target_id: "proj_new", after: values({ name: "New" }) });
    orgLog([added]);
    on("GET", `${ORG_LOG}/:event`, added);
    await renderApp(`${PATH}?event=evt_add`);
    const sheet = await screen.findByRole("dialog", { name: "project.created" });
    expect(await within(sheet).findByText("After")).toBeInTheDocument();
    expect(within(sheet).getByText("New")).toBeInTheDocument();
    expect(within(sheet).getByRole("button", { name: /proj_new/ })).toBeInTheDocument();
  });

  it("shows the values an event removed", async () => {
    const removed = auditEvent({ id: "evt_del", action: "project.deleted", target_kind: "project", target_id: "proj_old", before: values({ name: "Old" }) });
    orgLog([removed]);
    on("GET", `${ORG_LOG}/:event`, removed);
    await renderApp(`${PATH}?event=evt_del`);
    const sheet = await screen.findByRole("dialog", { name: "project.deleted" });
    expect(await within(sheet).findByText("Before")).toBeInTheDocument();
  });

  it("says when an event records no values", async () => {
    orgLog([old]);
    on("GET", `${ORG_LOG}/:event`, old);
    await renderApp(`${PATH}?event=evt_old`);
    const sheet = await screen.findByRole("dialog", { name: "org.updated" });
    expect(await within(sheet).findByText("No before or after values are kept for this kind of change.")).toBeInTheDocument();
    expect(within(sheet).queryByText("IP")).not.toBeInTheDocument();
    expect(within(sheet).queryByRole("heading", { name: "Rights" })).not.toBeInTheDocument();
  });

  it("says when an event doesn't exist and goes back", async () => {
    orgLog();
    on("GET", `${ORG_LOG}/:event`, apiError(404, "not_found", "No such event."));
    const { user, router } = await renderApp(`${PATH}?event=evt_gone`);
    expect(await screen.findByText("This event doesn't exist")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Back to the audit log" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
  });

  it("says when an event can't be shown", async () => {
    orgLog();
    on("GET", `${ORG_LOG}/:event`, apiError(403, "permission_denied", "You can't read this event."));
    await renderApp(`${PATH}?event=evt_secret`);
    expect(await screen.findByText("This event can't be shown right now")).toBeInTheDocument();
  });

  it("exports the filtered audit log through the browser", async () => {
    orgLog();
    on("GET", `${ORG_LOG}/export`, "");
    const { user } = await renderApp(`${PATH}?actor=${OTHER_USER}`);

    await table();
    await user.click(screen.getByRole("button", { name: "Export JSON Lines" }));
    expect(await notifications().findByText("Export started")).toBeInTheDocument();
    expect(logQuery()).toContainEqual({ actor: OTHER_USER, limit: "1" });
  });

  it("hides the export without Export audit log", async () => {
    orgLog(
      undefined,
      ALL_ORG_RIGHTS.filter((r) => r !== "audit_log.export"),
    );
    await renderApp(PATH);
    await table();
    expect(screen.queryByRole("button", { name: "Export JSON Lines" })).not.toBeInTheDocument();
  });

  it("opens a project event from the loaded rows", async () => {
    signedIn();
    projectData({ members: [projectMember()] });
    const event = auditEvent({ id: "evt_p", action: "member.added", actor: { kind: "user", id: "usr_grace" }, target_kind: "user", target_id: "usr_grace" });
    on("GET", "orgs/:org/projects/:project/audit-log", paged([event]));
    const { user } = await renderApp(projectPath("audit-log"));

    const row = within(await table()).getAllByRole("row")[1] as HTMLElement;
    expect(await within(row).findByRole("link", { name: "Grace Hopper" })).toHaveAttribute("href", `${projectPath("members")}?member=usr_grace`);
    await user.click(within(row).getByText("member.added"));
    const sheet = await screen.findByRole("dialog", { name: "member.added" });
    expect(within(sheet).getByText("User")).toBeInTheDocument();
    expect(requests("GET", "orgs/:org/audit-log/:event")).toHaveLength(0);
  });

  it("can't show a project event that isn't loaded", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/audit-log", paged([]));
    await renderApp(projectPath("audit-log?event=evt_elsewhere"));
    expect(await screen.findByText("This event can't be shown right now")).toBeInTheDocument();
  });

  it("waits for the project's events before opening the one the address names", async () => {
    signedIn();
    projectData();
    let release = () => {};
    const held = new Promise<void>((resolve) => (release = resolve));
    const event = auditEvent({ id: "evt_p", action: "member.added" });
    on("GET", "orgs/:org/projects/:project/audit-log", async () => {
      await held;
      return paged([event]);
    });
    await renderApp(projectPath("audit-log?event=evt_p"));
    const sheet = await screen.findByRole("dialog", { name: "Event" });
    expect(within(sheet).queryByText("This event can't be shown right now")).not.toBeInTheDocument();
    release();
    expect(await screen.findByRole("dialog", { name: "member.added" })).toBeInTheDocument();
    expect(screen.queryByText("This event can't be shown right now")).not.toBeInTheDocument();
  });

  it("reads the install's audit log", async () => {
    signedIn();
    on("GET", "instance/users", paged([]));
    on("GET", "instance/orgs", paged([]));
    const event = auditEvent({
      id: "evt_i",
      action: "settings.updated",
      target_kind: "settings",
      target_id: "instance",
      after: values({ org_creation: "everyone" }),
    });
    on("GET", "instance/audit-log", paged([event]));
    on("GET", "instance/audit-log/:event", event);
    await renderApp("/settings/instance/audit-log?event=evt_i");

    const sheet = await screen.findByRole("dialog", { name: "settings.updated" });
    expect(await within(sheet).findByText("After")).toBeInTheDocument();
    expect(requests("GET", "instance/audit-log/:event").map((r) => r.params.event)).toEqual(["evt_i"]);
  });

  it("shows this year's times in the reader's language", async () => {
    orgLog([created]);
    await renderApp(PATH, { locale: "de" });
    await waitFor(() => expect(document.querySelector(`time[datetime="${created.at}"]`)).toHaveTextContent(/Okt/));
  });

  it("offers actors without an email and clears the actor, action and target filters", async () => {
    orgLog([]);
    on("GET", "orgs/:org/members", paged([member(), member({ user: { id: OTHER_USER, name: "Grace Hopper", email: null } })]));
    const { user, router } = await renderApp(`${PATH}?actor=${OTHER_USER}&action=key.create`);

    expect(await screen.findByText("No events match these filters")).toBeInTheDocument();
    const actor = screen.getByRole("combobox", { name: "Actor" });
    await waitFor(() => expect(actor).toHaveValue("Grace Hopper"));
    await user.clear(actor);
    await user.tab();
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("actor"));

    const action = screen.getByRole("combobox", { name: "Action" });
    await user.clear(action);
    await user.tab();
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("action"));

    const target = screen.getByRole("searchbox", { name: "Target id" });
    await user.type(target, "   {Enter}");
    expect(router.state.location.search).not.toHaveProperty("target");
    await user.clear(target);
    await user.type(target, "key_web");
    await user.tab();
    await waitFor(() => expect(router.state.location.search).toMatchObject({ target: "key_web" }));
  });

  it("clears every filter, the target too, from the empty state that nothing matches", async () => {
    orgLog([]);
    const { user, router } = await renderApp(`${PATH}?actor=${OTHER_USER}&action=key.create&target=key_web&from=2026-10-01&to=2026-10-03&by_agents=true`);
    expect(await screen.findByText("No events match these filters")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Clear filters" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
    expect(screen.getByRole("searchbox", { name: "Target id" })).toHaveValue("");
    expect(await screen.findByText("No events yet")).toBeInTheDocument();
  });

  it("removes the target filter at once with Clear search or Escape", async () => {
    orgLog();
    const { user, router } = await renderApp(`${PATH}?target=key_web`);
    const target = await screen.findByRole("searchbox", { name: "Target id" });
    expect(target).toHaveValue("key_web");

    await user.click(screen.getByRole("button", { name: "Clear search" }));
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("target"));
    expect(target).toHaveValue("");
    expect(target).toHaveFocus();
    await waitFor(() => expect(logQuery().at(-1)).not.toHaveProperty("target"));

    await user.type(target, "key_web{Enter}");
    await waitFor(() => expect(router.state.location.search).toMatchObject({ target: "key_web" }));
    await user.keyboard("{Escape}");
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("target"));
    expect(target).toHaveValue("");
  });

  it("shows the export's progress and doesn't start a second one", async () => {
    orgLog();
    installPicker();
    const stream = streamedExport();
    const { user } = await renderApp(PATH);

    await table();
    await user.click(screen.getByRole("button", { name: "Export JSON Lines" }));
    expect(await notifications().findAllByText("Exporting audit events")).not.toHaveLength(0);
    stream.push(2048);
    expect(await notifications().findAllByText("Exporting audit events · 2.0 KB")).not.toHaveLength(0);
    await user.click(screen.getByRole("button", { name: "Export JSON Lines" }));
    expect(requests("GET", `${ORG_LOG}/export`)).toHaveLength(1);
    stream.end();
    expect(await notifications().findByText("Audit log exported")).toBeInTheDocument();
  });
});
