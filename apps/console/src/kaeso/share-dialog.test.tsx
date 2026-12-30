import { setFormatTimeZone } from "@logicplanes/kaeso-ui/format";
import { act, renderHook, screen, waitFor, within } from "@testing-library/react";
import type { UserEvent } from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ALL_ORG_RIGHTS, ORG, USER, signedIn, whoAmI, withRights, without } from "~/test/fixtures";
import type { SharedLinkView, SharedView } from "~/api/generated/types";
import { hoverReason, notifications } from "~/test/fixtures/org";
import { SHARE_URL, sharedLink, sharedRow, sharedView } from "~/test/fixtures/share";
import { overview } from "~/test/fixtures/overview";
import { projectData, projectPath } from "~/test/fixtures/project";
import { apiError, on, page, requests } from "~/test/network";
import { asPhone, onScreen } from "~/test/phone";
import { renderApp } from "~/test/render";
import { member, membersData } from "~/test/fixtures/org";
import { lastDays } from "./share";
import { defaultTitle } from "./share-choices";
import { gains } from "./share-parts";

const PERIOD = "from=2026-10-01&to=2026-10-14";
const LINKS = "orgs/:org/shared-links";

function usageApi() {
  on("GET", "orgs/:org/projects/:project/usage/span", { first_day: "2026-09-01", last_day: "2026-10-14" });
  on("GET", "orgs/:org/projects/:project/usage", { data: [] });
  on("GET", "orgs/:org/projects/:project/usage/timeline", { data: [] });
}

function policy(allow: string, max_days: number | null) {
  on("GET", "orgs/:org/security", {
    require_2fa: false,
    require_sso: false,
    sso: null,
    sso_default_role: null,
    sso_redirect_url: "https://console.northwind.test/platform/v1/auth/oidc/org_northwind/callback",
    saml_acs_url: "https://console.northwind.test/platform/v1/auth/saml/org_northwind/acs",
    saml_entity_id: "https://console.northwind.test/platform/v1/auth/saml/org_northwind/metadata",
    max_key_lifetime_days: null,
    shared_links: { allow, max_days },
  });
}

const WINDOW = "Share a read-only page";

/** The gateway's answers to the window: what a link would show, the links there are, and one that is made. */
function sharing({ links = [], shows = {} }: { links?: SharedLinkView[]; shows?: Partial<SharedView> } = {}) {
  let made = links;
  on("POST", `${LINKS}/preview`, sharedView({ title: "", ...shows }));
  on("GET", LINKS, () => page(made));
  on("POST", LINKS, ({ body }: { body: Record<string, unknown> }) => {
    const link = sharedLink({
      id: `shl_new${made.length}`,
      title: body["title"] as string,
      audience: body["audience"] as string,
      views: 0,
      last_opened_at: null,
    });
    made = [link, ...made];
    return { link, url: SHARE_URL };
  });
}

async function openWindow(path: string) {
  const { user } = await renderApp(path);
  const share = await screen.findByRole("button", { name: "Share" });
  await waitFor(() => expect(share).toBeEnabled());
  await user.click(await screen.findByRole("button", { name: "Share" }));
  return { user, dialog: await screen.findByRole("dialog", { name: WINDOW }) };
}

const names = (dialog: HTMLElement) => within(dialog).getByRole("button", { name: "Title, names and more" });
const more = async (user: UserEvent, dialog: HTMLElement) => {
  if (names(dialog).getAttribute("aria-expanded") !== "true") await user.click(names(dialog));
};
const copyLink = (dialog: HTMLElement) => within(dialog).getByRole("button", { name: /^(Copy link|Link copied)$/ });
const choose = async (user: UserEvent, dialog: HTMLElement, field: string, option: RegExp | string) => {
  await user.click(within(dialog).getByRole("combobox", { name: field }));
  await user.click(await screen.findByRole("option", { name: option }));
};
/** The page drawn small; it is out of reach for keyboard and screen reader, which hear its caption instead. */
const miniature = (dialog: HTMLElement) => dialog.querySelector(".shared-miniature") as HTMLElement;

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  Reflect.deleteProperty(navigator, "share");
});

const SUM = { requests: 1, errors: 0, input_tokens: 1, output_tokens: 0, cache_read_tokens: 0, cache_write_tokens: 0, cost: null, tool_calls: null };
const STEPS = Object.fromEntries(Object.entries(SUM).map(([k, v]) => [k, v === null ? null : [v]]));
const PART = { key: null, name: null, number: null, sum: SUM, compared: SUM, before: SUM, change: SUM, steps: STEPS, steps_before: STEPS };
const SPLIT = {
  by: "project",
  step: "day",
  from: "2026-10-14",
  to: "2026-10-14",
  before_from: "2026-10-07",
  before_to: "2026-10-07",
  before_counted: "whole",
  counted_since: null,
  compared_until: null,
  currency: "USD",
  steps: ["2026-10-14"],
  steps_before: ["2026-10-07"],
  first_partial: false,
  last_partial: false,
  total: PART,
  other: null,
  groups_total: 1,
};

describe("sharing a page as a read-only link", () => {
  it("leaves the analytics header only Share's icon on a phone, and it still opens the dialog", async () => {
    asPhone();
    signedIn();
    projectData();
    usageApi();
    policy("anyone", null);
    sharing();
    const { user } = await renderApp(projectPath(`analytics?${PERIOD}`));

    const share = await screen.findByRole("button", { name: "Share" });
    expect(share).not.toHaveTextContent("Share");
    await user.click(share);
    expect(await screen.findByRole("dialog", { name: WINDOW })).toBeInTheDocument();
  });

  it.each([600, 1440])("is its picture alone in a page's header, %dpx wide with a mouse", async (width) => {
    onScreen({ width });
    signedIn();
    projectData();
    policy("anyone", null);
    sharing();
    const { user } = await renderApp(projectPath("limits"));
    const share = await screen.findByRole("button", { name: "Share" });
    expect(share).not.toHaveTextContent("Share");
    await waitFor(() => expect(share).toBeEnabled());
    await user.click(await screen.findByRole("button", { name: "Share" }));
    expect(await screen.findByRole("dialog", { name: WINDOW })).toBeInTheDocument();
  });

  it("names the project in the title before the organization's list of projects is in", async () => {
    signedIn();
    projectData();
    usageApi();
    policy("anyone", null);
    sharing();
    on("GET", "orgs/:org/projects", () => new Promise(() => {}));
    const { user } = await renderApp(projectPath(`analytics?${PERIOD}`));

    await user.click(await screen.findByRole("button", { name: "Share" }));
    const dialog = await screen.findByRole("dialog", { name: WINDOW });
    await more(user, dialog);
    expect(within(dialog).getByRole("textbox", { name: "Title" })).toHaveValue("Checkout assistant usage");
  });

  it("shows the page the other person gets, and each choice in it at once", async () => {
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(1072);
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(520);
    signedIn();
    projectData();
    usageApi();
    policy("anyone", null);
    sharing({
      shows: {
        costs: true,
        days: [sharedRow({ cost: "7.5" })],
        breakdowns: [{ by: "member", rows: [sharedRow({ key: null, name: "Grace Hopper", number: 1, cost: "7.5" })] }],
      },
    });
    const { user, dialog } = await openWindow(projectPath(`analytics?${PERIOD}`));
    const mini = miniature(dialog);
    expect(await within(mini).findByText("Checkout assistant usage")).toBeInTheDocument();
    expect(mini.firstElementChild).toHaveAttribute("inert");
    expect(within(dialog).getByText("What the other person sees: Checkout assistant usage, 13 October to 14 October 2026")).toBeInTheDocument();
    expect(mini).toHaveTextContent("Grace Hopper");
    expect(mini).not.toHaveTextContent("$7.50");

    await user.click(within(dialog).getByRole("switch", { name: "Show what it cost" }));
    expect(mini).toHaveTextContent("$7.50");
    await more(user, dialog);
    await user.click(within(dialog).getByRole("checkbox", { name: "Member names" }));
    expect(mini).toHaveTextContent("Member 1");
    expect(mini).not.toHaveTextContent("Grace Hopper");
    const title = within(dialog).getByRole("textbox", { name: "Title" });
    await user.click(within(dialog).getByRole("checkbox", { name: "The project's name" }));
    expect(title).toHaveValue("Usage");
    await user.clear(title);
    await user.type(title, "For finance");
    expect(within(mini).getByRole("heading", { level: 1, hidden: true })).toHaveTextContent("For finance");
    expect(mini).toHaveAttribute("data-theme", "light");
    await user.click(within(dialog).getByRole("button", { name: "Show it in the dark" }));
    expect(mini).toHaveAttribute("data-theme", "dark");
    await user.click(within(dialog).getByRole("button", { name: "Show it in the light" }));
    expect(mini).toHaveAttribute("data-theme", "light");
    expect(requests("POST", `${LINKS}/preview`), "one answer holds every choice").toHaveLength(1);
  });

  it("says on the small page until when it can be viewed, as chosen beside it, and nothing where there is no end", async () => {
    signedIn();
    projectData();
    usageApi();
    policy("anyone", null);
    // The preview is of a link for a day, whatever is chosen.
    sharing({ shows: { expires_at: "2026-10-15T09:30:00Z" } });
    const { user, dialog } = await openWindow(projectPath(`analytics?${PERIOD}`));
    const ends = () => /You can view this page until (.*?)\./.exec(miniature(dialog).textContent ?? "")?.[1];
    const chosen = () => within(dialog).getByRole("combobox", { name: "How long it works" });
    await within(miniature(dialog)).findByText("Checkout assistant usage");
    for (const days of [/^For 30 days/, /^For 7 days/, /^For a day/]) {
      await choose(user, dialog, "How long it works", days);
      expect(ends()).toMatch(/^\d+ \w+ \d{4}$/);
      expect(chosen()).toHaveTextContent(`until ${ends()}`);
    }
    await choose(user, dialog, "How long it works", "No end date");
    expect(ends()).toBeUndefined();
  });

  it("keeps its light and dark off the small page, which it would cover", async () => {
    signedIn();
    projectData();
    usageApi();
    policy("anyone", null);
    sharing();
    const { dialog } = await openWindow(projectPath(`analytics?${PERIOD}`));
    const button = await within(dialog).findByRole("button", { name: "Show it in the dark" });
    expect(miniature(dialog)).not.toContainElement(button);
    expect(miniature(dialog).compareDocumentPosition(button) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(button.closest(".absolute")).toBeNull();
  });

  it("shows which names a page gives away as soon as anyone may open it, until somebody closes that part", async () => {
    signedIn();
    projectData();
    usageApi();
    policy("anyone", null);
    sharing();
    const { user, dialog } = await openWindow(projectPath(`analytics?${PERIOD}`));
    expect(names(dialog)).toHaveAttribute("aria-expanded", "false");
    await choose(user, dialog, "Who can open it", /^Anyone with the link/);
    expect(names(dialog)).toHaveAttribute("aria-expanded", "true");
    for (const name of ["The organization's name", "The project's name", "Member names", "Key names"])
      expect(within(dialog).getByRole("checkbox", { name }), "nothing is hidden by itself").toBeChecked();
    const group = within(dialog).getByRole("group", { name: "Names it shows" });
    const title = within(dialog).getByRole("textbox", { name: "Title" });
    expect(group.compareDocumentPosition(title), "they come first, so a phone shows them too").toBe(Node.DOCUMENT_POSITION_FOLLOWING);
    await waitFor(() => expect(within(dialog).getByRole("combobox", { name: "Who can open it" })).toHaveFocus());

    await choose(user, dialog, "Who can open it", "Members of this organization");
    expect(names(dialog), "going back leaves it as it is").toHaveAttribute("aria-expanded", "true");
    await choose(user, dialog, "Who can open it", /^Anyone with the link/);
    await user.click(names(dialog));
    await choose(user, dialog, "How long it works", "No end date");
    await choose(user, dialog, "Who can open it", /^Anyone with the link/);
    expect(names(dialog), "who closed it has it closed").toHaveAttribute("aria-expanded", "false");
  });

  it("makes the link and copies it in one press, and another only for other choices", async () => {
    signedIn();
    projectData();
    usageApi();
    policy("anyone", null);
    sharing();
    const { user, dialog } = await openWindow(projectPath(`analytics?${PERIOD}`));
    await user.click(within(dialog).getByRole("switch", { name: "Show what it cost" }));
    await choose(user, dialog, "Who can open it", /^Anyone with the link/);
    await choose(user, dialog, "How long it works", "No end date");
    await more(user, dialog);
    await user.click(within(dialog).getByRole("checkbox", { name: "Key names" }));
    await user.click(within(dialog).getByRole("checkbox", { name: "The organization's name" }));
    await user.click(copyLink(dialog));

    expect(await within(dialog).findByRole("button", { name: "Link copied" })).toBeInTheDocument();
    expect(await navigator.clipboard.readText()).toBe(SHARE_URL);
    expect(await within(dialog).findByRole("heading", { name: "Links to this page" })).toBeInTheDocument();
    expect(requests("POST", LINKS).map((r) => r.body)).toEqual([
      {
        kind: "analytics",
        project: "proj_checkout",
        title: "Checkout assistant usage",
        live: true,
        days: 14,
        show_costs: true,
        hide_members: false,
        hide_keys: true,
        hide_projects: false,
        hide_organization: true,
        leave_out: [],
        audience: "anyone",
        metric: "cost",
      },
    ]);
    await user.click(copyLink(dialog));
    expect(requests("POST", LINKS)).toHaveLength(1);
    await user.click(within(dialog).getByRole("switch", { name: "Show what it cost" }));
    await user.click(copyLink(dialog));
    await waitFor(() => expect(requests("POST", LINKS)).toHaveLength(2));
    expect(requests("POST", LINKS)[1]?.body).toMatchObject({ show_costs: false, metric: "requests" });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("shows the address to copy by hand where the browser copies nothing", async () => {
    signedIn();
    projectData();
    usageApi();
    policy("anyone", null);
    sharing();
    const { user, dialog } = await openWindow(projectPath(`analytics?${PERIOD}`));
    vi.spyOn(navigator.clipboard, "write").mockRejectedValue(new Error("no"));
    vi.spyOn(navigator.clipboard, "writeText").mockRejectedValue(new Error("no"));
    document.execCommand = () => false;
    await user.click(copyLink(dialog));
    expect(await within(dialog).findByText(SHARE_URL)).toBeInTheDocument();
    expect(within(dialog).queryByRole("button", { name: "Link copied" })).not.toBeInTheDocument();
    await user.click(within(dialog).getByRole("switch", { name: "Show what it cost" }));
    expect(within(dialog).queryByText(SHARE_URL), "other choices have no link yet").not.toBeInTheDocument();
  });

  it("shows the page on a read-only demo, says why it makes no link there, and offers nothing it refuses", async () => {
    signedIn({ session: whoAmI({ demo: true }) });
    projectData();
    usageApi();
    policy("anyone", null);
    sharing({ links: [sharedLink()] });
    Object.defineProperty(navigator, "share", { value: vi.fn(), configurable: true });
    const { user, dialog } = await openWindow(projectPath(`analytics?${PERIOD}`));
    expect(await within(miniature(dialog)).findByText("Checkout assistant usage")).toBeInTheDocument();
    const button = within(dialog).getByRole("button", { name: "Copy link" });
    expect(button).toBeDisabled();
    expect(button).toHaveAccessibleDescription("This demo is read-only; install Kaeso to share a page");
    expect(within(dialog).getByText("This demo is read-only; install Kaeso to share a page")).toBeInTheDocument();
    for (const name of ["Email", "Send with another app"]) expect(within(dialog).queryByRole("button", { name })).not.toBeInTheDocument();
    const list = await within(dialog).findByRole("grid", { name: "Links to this page" });
    expect(within(list).getByText(/October spend/)).toBeInTheDocument();
    expect(within(list).queryByRole("button")).not.toBeInTheDocument();
    await user.click(within(dialog).getByRole("switch", { name: "Show what it cost" }));
    await more(user, dialog);
    await user.type(within(dialog).getByRole("textbox", { name: "Title" }), "{Enter}");
    expect(requests("POST", LINKS)).toHaveLength(0);
  });

  it("sends nothing where no link could be made, and says so", async () => {
    signedIn();
    projectData();
    usageApi();
    policy("anyone", null);
    sharing();
    on("POST", LINKS, apiError(503, "unavailable", "The gateway failed."));
    const share = vi.fn();
    Object.defineProperty(navigator, "share", { value: share, configurable: true });
    const assign = vi.spyOn(window.location, "assign").mockImplementation(() => undefined);
    const { user, dialog } = await openWindow(projectPath(`analytics?${PERIOD}`));
    for (const name of [/^Copy link$/, "Email", "Send with another app"]) {
      const before = requests("POST", LINKS).length;
      const button = within(dialog).getByRole("button", { name });
      await waitFor(() => expect(button).toBeEnabled());
      await user.click(button);
      await waitFor(() => expect(requests("POST", LINKS)).toHaveLength(before + 1));
    }
    expect(await notifications().findAllByText("The gateway failed.")).not.toHaveLength(0);
    expect(share).not.toHaveBeenCalled();
    expect(assign).not.toHaveBeenCalled();
    expect(within(dialog).queryByRole("button", { name: "Link copied" })).not.toBeInTheDocument();
  });

  it("goes back to Copy link after a moment, and writes the text itself where the browser takes no promise", async () => {
    vi.stubGlobal("ClipboardItem", undefined);
    const { copyLater, useCopied } = await import("./share-copy");
    expect(await copyLater(Promise.resolve(SHARE_URL))).toBe(true);
    expect(await navigator.clipboard.readText()).toBe(SHARE_URL);
    const { result } = renderHook(() => useCopied(20));
    act(() => result.current[1]("link"));
    expect(result.current[0]).toBe("link");
    await waitFor(() => expect(result.current[0]).toBeNull());
  });

  it("writes an email for a budget without a period, an end or a sign-in, and takes a share menu that was closed", async () => {
    signedIn();
    projectData();
    policy("anyone", null);
    sharing({ shows: { kind: "budget", days: [], breakdowns: [] } });
    Object.defineProperty(navigator, "share", { value: vi.fn().mockRejectedValue(new DOMException("closed", "AbortError")), configurable: true });
    const assign = vi.spyOn(window.location, "assign").mockImplementation(() => undefined);
    const { user, dialog } = await openWindow(projectPath("limits"));
    await choose(user, dialog, "Who can open it", /^Anyone with the link/);
    await choose(user, dialog, "How long it works", "No end date");
    await user.click(within(dialog).getByRole("button", { name: "Email" }));
    await waitFor(() => expect(assign).toHaveBeenCalledOnce());
    expect(new URL(String(assign.mock.calls[0]?.[0])).searchParams.get("body")).toBe(`Checkout assistant budgets\r\n\r\n${SHARE_URL}\r\n`);
    await user.click(within(dialog).getByRole("button", { name: "Send with another app" }));
    await waitFor(() => expect(navigator.share).toHaveBeenCalledOnce());
    expect(within(dialog).queryByText(SHARE_URL), "somebody closed the menu again").not.toBeInTheDocument();
    expect(requests("POST", LINKS)).toHaveLength(1);
  });

  it("shows the address where the press was too long ago for the browser's share menu, and the next press opens it", async () => {
    signedIn();
    projectData();
    usageApi();
    policy("anyone", null);
    sharing();
    const share = vi.fn().mockRejectedValueOnce(new DOMException("no press", "NotAllowedError")).mockResolvedValue(undefined);
    Object.defineProperty(navigator, "share", { value: share, configurable: true });
    const { user, dialog } = await openWindow(projectPath(`analytics?${PERIOD}`));
    const send = within(dialog).getByRole("button", { name: "Send with another app" });
    await user.click(send);
    expect(await within(dialog).findByText(SHARE_URL)).toBeInTheDocument();
    await user.click(send);
    await waitFor(() => expect(share).toHaveBeenCalledTimes(2));
    expect(requests("POST", LINKS), "the same link").toHaveLength(1);
    await waitFor(() => expect(within(dialog).queryByText(SHARE_URL)).not.toBeInTheDocument());
  });

  it("gives the clipboard the promise in the press itself, as Safari asks", async () => {
    const written: Promise<Blob>[] = [];
    vi.stubGlobal("ClipboardItem", function (parts: Record<"text/plain", Promise<Blob>>) {
      written.push(parts["text/plain"]);
    });
    const { copyLater } = await import("./share-copy");
    const write = vi.fn(async () => undefined);
    vi.spyOn(navigator, "clipboard", "get").mockReturnValue({ write } as unknown as Clipboard);
    let arrive = (_: string) => {};
    const done = copyLater(new Promise((r) => (arrive = r)));
    expect(write).toHaveBeenCalledOnce();
    arrive(SHARE_URL);
    expect(await done).toBe(true);
    expect(await (await written[0])?.text()).toBe(SHARE_URL);
  });

  it("writes an email and hands the link to other apps, each with the link it needs", async () => {
    signedIn();
    projectData();
    usageApi();
    policy("anyone", 7);
    sharing();
    const share = vi.fn(async () => undefined);
    Object.defineProperty(navigator, "share", { value: share, configurable: true });
    const went: string[] = [];
    vi.spyOn(window.location, "assign").mockImplementation((to) => void went.push(String(to)));
    const { user, dialog } = await openWindow(projectPath(`analytics?${PERIOD}`));
    await within(miniature(dialog)).findByText("Checkout assistant usage");
    await user.click(within(dialog).getByRole("button", { name: "Email" }));
    await waitFor(() => expect(went).toHaveLength(1));
    const mail = new URL(went[0] ?? "");
    expect(mail.searchParams.get("subject")).toBe("Checkout assistant usage");
    expect(mail.searchParams.get("body")).toMatch(
      /^Checkout assistant usage\r\n13 October to 14 October 2026\r\nFor 7 days, until .*\r\nSign in to Kaeso with your account to see it\.\r\n\r\nhttps:/,
    );
    await user.click(within(dialog).getByRole("button", { name: "Send with another app" }));
    await waitFor(() => expect(share).toHaveBeenCalledWith({ title: "Checkout assistant usage", url: SHARE_URL }));
    expect(requests("POST", LINKS)).toHaveLength(1);
  });

  it("offers members only and the organization's longest time when that's all it allows", async () => {
    signedIn();
    projectData();
    usageApi();
    policy("members", 7);
    sharing();
    const { user, dialog } = await openWindow(projectPath(`analytics?${PERIOD}`));
    await more(user, dialog);
    await choose(user, dialog, "Numbers", "This period, as it is now");
    expect(miniature(dialog)).toHaveTextContent("Counted 14 Oct 2026");
    await user.click(within(dialog).getByRole("combobox", { name: "Who can open it" }));
    expect(await screen.findByRole("option", { name: /^Anyone with the link/ })).toHaveAttribute("aria-disabled", "true");
    await user.keyboard("{Escape}");
    await user.click(within(dialog).getByRole("combobox", { name: "How long it works" }));
    expect((await screen.findAllByRole("option")).map((o) => o.textContent?.split(",")[0])).toEqual(["For a day", "For 7 days"]);
    await user.click(await screen.findByRole("option", { name: /^For a day/ }));
    await user.click(copyLink(dialog));
    await waitFor(() => expect(requests("POST", LINKS)).toHaveLength(1));
    expect(requests("POST", LINKS)[0]?.body).toMatchObject({ live: false, from: "2026-10-01", to: "2026-10-14", audience: "members", expires_in_days: 1 });
  });

  it("needs a title to go on, and works without its picture of the page", async () => {
    signedIn();
    projectData();
    usageApi();
    policy("members", 90);
    sharing();
    on("POST", `${LINKS}/preview`, apiError(503, "unavailable", "The gateway failed."));
    const { user, dialog } = await openWindow(projectPath(`analytics?${PERIOD}`));
    expect(await within(dialog).findByText("The page can't be shown here right now")).toBeInTheDocument();
    await more(user, dialog);
    await user.clear(within(dialog).getByRole("textbox", { name: "Title" }));
    await hoverReason(user, copyLink(dialog), "Give the link a title");
    await user.click(copyLink(dialog));
    expect(requests("POST", LINKS)).toHaveLength(0);
    await user.type(within(dialog).getByRole("textbox", { name: "Title" }), "October{Enter}");
    await waitFor(() => expect(requests("POST", LINKS)).toHaveLength(1));
  });

  it("offers no sharing without the right", async () => {
    withRights(ALL_ORG_RIGHTS.filter((r) => r !== "usage.share"));
    projectData();
    usageApi();
    await renderApp(projectPath(`analytics?${PERIOD}`));
    await screen.findByRole("heading", { name: "Analytics" });
    expect(screen.queryByRole("button", { name: "Share" })).not.toBeInTheDocument();
  });

  it("says why a link can't be shared while links are off", async () => {
    signedIn();
    projectData();
    usageApi();
    policy("off", 90);
    const { user } = await renderApp(projectPath(`analytics?${PERIOD}`));
    const share = await screen.findByRole("button", { name: "Share" });
    await waitFor(() => expect(share).toHaveAttribute("aria-disabled", "true"));
    await hoverReason(user, share, "This organization doesn't allow shared links; ask one of its admins");
  });
});

describe("sharing from other pages", () => {
  async function shareFrom(path: string) {
    sharing();
    const { user, dialog } = await openWindow(path);
    await more(user, dialog);
    return { user, dialog };
  }

  it("shares the organization's analytics under its name", async () => {
    signedIn();
    on("GET", "orgs/:org/usage", { data: [] });
    on("GET", "orgs/:org/usage/span", { first_day: "2026-09-01", last_day: "2026-10-14" });
    on("GET", "orgs/:org/usage/timeline", { data: [] });
    policy("members", 90);
    const { user, dialog } = await shareFrom(`/orgs/${ORG}/analytics?${PERIOD}`);
    expect(within(dialog).getByRole("textbox", { name: "Title" })).toHaveValue("Northwind Labs usage");
    expect(within(dialog).getByRole("checkbox", { name: "Project names" })).toBeInTheDocument();
    await user.click(copyLink(dialog));
    await waitFor(() => expect(requests("POST", LINKS)).toHaveLength(1));
    expect(requests("POST", LINKS)[0]?.body).not.toHaveProperty("project");
  });

  it("shares a project's budgets for the day", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/limits", { data: [], has_more: false, next_cursor: null });
    policy("members", 90);
    const { user, dialog } = await shareFrom(projectPath("limits"));
    expect(within(dialog).getByRole("textbox", { name: "Title" })).toHaveValue("Checkout assistant budgets");
    expect(within(dialog).queryByRole("combobox", { name: "Numbers" })).not.toBeInTheDocument();
    expect(within(dialog).getByRole("checkbox", { name: "Key names" })).toBeInTheDocument();
    await user.click(copyLink(dialog));
    await waitFor(() => expect(requests("POST", LINKS)).toHaveLength(1));
    expect(requests("POST", LINKS)[0]?.body).toMatchObject({ kind: "budget", project: "proj_checkout", days: 1, expires_in_days: 30 });
  });

  it("offers no costs to someone who can't see them, and shares none", async () => {
    signedIn({ projectRights: without("costs.view") });
    projectData();
    on("GET", "orgs/:org/projects/:project/limits", { data: [], has_more: false, next_cursor: null });
    policy("members", 90);
    const { user, dialog } = await shareFrom(projectPath("limits"));
    expect(within(dialog).getByRole("checkbox", { name: "Key names" })).toBeInTheDocument();
    expect(within(dialog).queryByRole("switch", { name: "Show what it cost" })).not.toBeInTheDocument();
    await user.click(copyLink(dialog));
    await waitFor(() => expect(requests("POST", LINKS)).toHaveLength(1));
    expect(requests("POST", LINKS)[0]?.body).toMatchObject({ kind: "budget", show_costs: false });
  });

  it("names the project in the title also when the organization's list of projects can't be read", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/limits", { data: [], has_more: false, next_cursor: null });
    on("GET", "orgs/:org/projects", apiError(503, "unavailable", "The gateway failed."));
    policy("members", 90);
    const { dialog } = await shareFrom(projectPath("limits"));
    expect(within(dialog).getByRole("textbox", { name: "Title" })).toHaveValue("Checkout assistant budgets");
  });

  it("shares a project's summary of the last 30 days, without names of members or keys to hide", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/overview", overview());
    policy("members", 90);
    const { user, dialog } = await shareFrom(projectPath(""));
    expect(within(dialog).getByRole("textbox", { name: "Title" })).toHaveValue("Checkout assistant summary");
    expect(within(dialog).queryByRole("checkbox", { name: "Member names" })).not.toBeInTheDocument();
    expect(within(dialog).queryByRole("checkbox", { name: "Key names" })).not.toBeInTheDocument();
    expect(within(dialog).getByRole("checkbox", { name: "The project's name" })).toBeInTheDocument();
    await user.click(copyLink(dialog));
    await waitFor(() => expect(requests("POST", LINKS)).toHaveLength(1));
    expect(requests("POST", LINKS)[0]?.body).toMatchObject({ kind: "project_card", days: 30 });
  });

  it("shares one's own stats, named until member names are hidden", async () => {
    signedIn();
    membersData([member()]);
    policy("members", 90);
    const { user, dialog } = await shareFrom(`/settings/orgs/${ORG}/members?member=${USER}`);
    const title = within(dialog).getByRole("textbox", { name: "Title" });
    expect(title).toHaveValue("Ada Okafor's usage");
    expect(within(dialog).getByRole("checkbox", { name: "Project names" })).toBeInTheDocument();
    await user.click(within(dialog).getByRole("checkbox", { name: "Member names" }));
    expect(title).toHaveValue("A member's usage");
    await user.click(copyLink(dialog));
    await waitFor(() => expect(requests("POST", LINKS)).toHaveLength(1));
    expect(requests("POST", LINKS)[0]?.body).toMatchObject({ kind: "member", member: USER, title: "A member's usage", hide_members: true, days: 30 });
  });
});

describe("links to the page that are there already", () => {
  const start = async (links: SharedLinkView[], path = projectPath(`analytics?${PERIOD}`)) => {
    signedIn();
    projectData();
    usageApi();
    policy("anyone", null);
    sharing({ links });
    on("POST", `${LINKS}/:link/copy`, { url: SHARE_URL });
    on("GET", `${LINKS}/:link/preview`, sharedView({ title: "October spend", costs: true, days: [sharedRow({ cost: "7.5" })] }));
    const opened = await openWindow(path);
    return { ...opened, list: await within(opened.dialog).findByRole("grid", { name: "Links to this page" }) };
  };

  it("says who can open them, until when and how often it was, and copies one again", async () => {
    const { user, list } = await start([
      sharedLink(),
      sharedLink({ id: "shl_2", title: "Checkout assistant usage", audience: "members", expires_at: null, views: 1, created_by: "usr_grace" }),
      sharedLink({ id: "shl_3", title: "Elsewhere", project: "proj_search" }),
      sharedLink({ id: "shl_4", kind: "budget", title: "Budgets" }),
    ]);
    const [first, second, ...others] = within(list).getAllByRole("row") as [HTMLElement, HTMLElement];
    expect(others).toHaveLength(0);
    expect(first).toHaveTextContent(/Anyone with the link.*October spend · Until 13 Nov 2026 · Opened 3 times, last/);
    expect(second).toHaveTextContent(/Only members.*No end date · Opened once, .* · Made by someone else/);
    await user.click(within(first).getByRole("button", { name: "Copy the link October spend" }));
    expect(await within(first).findByRole("button", { name: "Link copied" })).toBeInTheDocument();
    expect(await navigator.clipboard.readText()).toBe(SHARE_URL);
    expect(requests("POST", `${LINKS}/:link/copy`).map((r) => r.path)).toEqual([`/platform/v1/orgs/${ORG}/shared-links/shl_1/copy`]);
  });

  it("shows three, and the rest on a press", async () => {
    const { user, dialog, list } = await start([1, 2, 3, 4].map((n) => sharedLink({ id: `shl_${n}` })));
    expect(within(list).getAllByRole("row")).toHaveLength(3);
    await user.click(within(dialog).getByRole("button", { name: "Show all 4" }));
    expect(within(list).getAllByRole("row")).toHaveLength(4);
  });

  it("changes one in the same window and keeps its address", async () => {
    const { user, dialog } = await start([sharedLink({ hide_keys: true })]);
    on("PATCH", `${LINKS}/:link`, sharedLink());
    await user.click(within(dialog).getByRole("button", { name: "Actions for October spend" }));
    await user.click(await screen.findByRole("menuitem", { name: "Change" }));
    await screen.findByRole("heading", { name: "Change the link" });
    const change = dialog;
    const save = within(change).getByRole("button", { name: "Save" });
    expect(within(change).getByRole("combobox", { name: "How long it works" })).toHaveTextContent("Until 13 Nov 2026");
    await user.click(await within(change).findByRole("switch", { name: "Show what it cost" }));
    await choose(user, change, "How long it works", "No end date");
    await more(user, change);
    await choose(user, change, "Numbers", "This period, as it is now");
    await user.click(within(change).getByRole("checkbox", { name: "Key names" }));
    await user.click(save);
    await waitFor(() => expect(requests("PATCH", `${LINKS}/:link`)).toHaveLength(1));
    expect(requests("PATCH", `${LINKS}/:link`)[0]?.body, "nothing that wasn't changed").toEqual({
      show_costs: false,
      hide_keys: false,
      metric: "requests",
      live: false,
      from: "2026-10-13",
      to: "2026-10-14",
      expires_in_days: null,
    });
    expect(await notifications().findByText("Link changed; its address is the same")).toBeInTheDocument();
    expect(await screen.findByRole("dialog", { name: WINDOW })).toBeInTheDocument();
  });

  it("makes a fixed one live again with as many days, under a new title and for a week", async () => {
    const { user, dialog } = await start([sharedLink({ kind: "analytics", live: false, days: null, from: "2026-10-13", to: "2026-10-14", expires_at: null })]);
    on("PATCH", `${LINKS}/:link`, sharedLink());
    await user.click(within(dialog).getByRole("button", { name: "Actions for October spend" }));
    await user.click(await screen.findByRole("menuitem", { name: "Change" }));
    await within(dialog).findByRole("switch", { name: "Show what it cost" });
    await more(user, dialog);
    await choose(user, dialog, "Numbers", /^Always the last/);
    await choose(user, dialog, "How long it works", /^For 7 days/);
    const title = within(dialog).getByRole("textbox", { name: "Title" });
    await user.clear(title);
    await user.type(title, "Every day");
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", `${LINKS}/:link`)).toHaveLength(1));
    expect(requests("PATCH", `${LINKS}/:link`)[0]?.body).toEqual({ title: "Every day", live: true, days: 2, expires_in_days: 7 });
  });

  it("changes a link whose page can't be shown, and leaves its days to the gateway", async () => {
    const { user, dialog } = await start([sharedLink()]);
    on("GET", `${LINKS}/:link/preview`, apiError(503, "unavailable", "The gateway failed."));
    on("PATCH", `${LINKS}/:link`, sharedLink());
    await user.click(within(dialog).getByRole("button", { name: "Actions for October spend" }));
    await user.click(await screen.findByRole("menuitem", { name: "Change" }));
    expect(await within(dialog).findByText("The page can't be shown here right now")).toBeInTheDocument();
    await more(user, dialog);
    await choose(user, dialog, "Numbers", "This period, as it is now");
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", `${LINKS}/:link`)[0]?.body).toEqual({ live: false }));
  });

  it.each([
    ["anyone", "true"],
    ["members", "false"],
  ])("opens a link for %s with its names in sight: %s", async (audience, open) => {
    const { user, dialog } = await start([sharedLink({ audience })]);
    await user.click(within(dialog).getByRole("button", { name: "Actions for October spend" }));
    await user.click(await screen.findByRole("menuitem", { name: "Change" }));
    await within(dialog).findByRole("button", { name: "Save" });
    expect(names(dialog)).toHaveAttribute("aria-expanded", open);
  });

  it("goes back on Save where nothing was changed", async () => {
    const { user, dialog } = await start([sharedLink()]);
    await user.click(within(dialog).getByRole("button", { name: "Actions for October spend" }));
    await user.click(await screen.findByRole("menuitem", { name: "Change" }));
    await user.click(await within(dialog).findByRole("button", { name: "Save" }));
    expect(await within(dialog).findByRole("grid", { name: "Links to this page" })).toBeInTheDocument();
    expect(requests("PATCH", `${LINKS}/:link`)).toHaveLength(0);
  });

  it("says when an address can't be had or wasn't copied", async () => {
    const { user, list } = await start([sharedLink()]);
    const copy = within(list).getByRole("button", { name: "Copy the link October spend" });
    vi.spyOn(navigator.clipboard, "write").mockRejectedValue(new Error("no"));
    vi.spyOn(navigator.clipboard, "writeText").mockRejectedValue(new Error("no"));
    document.execCommand = () => false;
    await user.click(copy);
    expect(await notifications().findByText("The link wasn't copied; try again.")).toBeInTheDocument();
    on("POST", `${LINKS}/:link/copy`, apiError(409, "conflict", "Kaeso can't read this link's address any more; give it a new one."));
    await user.click(copy);
    expect(await notifications().findByText(/can't read this link's address/)).toBeInTheDocument();
    on("POST", `${LINKS}/:link/renew`, { link: sharedLink(), url: `${SHARE_URL}-new` });
    await user.click(within(list).getByRole("button", { name: "Actions for October spend" }));
    await user.click(await screen.findByRole("menuitem", { name: "New address" }));
    await user.click(await screen.findByRole("button", { name: "Copy new address" }));
    expect(await notifications().findByText("The address is new; copy it from the list")).toBeInTheDocument();
  });

  it("puts what can be done with a link at its row's end on a phone", async () => {
    asPhone();
    const { list } = await start([sharedLink()]);
    expect(within(list).getByRole("button", { name: "Copy the link October spend" })).toBeInTheDocument();
  });

  it("lets a title nobody typed follow the names, and asks before what was changed is lost", async () => {
    const { user, dialog } = await start([sharedLink({ title: "Checkout assistant usage" })]);
    await user.click(within(dialog).getByRole("button", { name: "Actions for Checkout assistant usage" }));
    await user.click(await screen.findByRole("menuitem", { name: "Change" }));
    await screen.findByRole("heading", { name: "Change the link" });
    const change = dialog;
    await within(change).findByRole("switch", { name: "Show what it cost" });
    await more(user, change);
    await user.click(within(change).getByRole("checkbox", { name: "The project's name" }));
    expect(within(change).getByRole("textbox", { name: "Title" })).toHaveValue("Usage");
    await user.keyboard("{Escape}");
    await user.click(await screen.findByRole("button", { name: "Go back" }));
    await user.click(within(change).getByRole("button", { name: "Back" }));
    await user.click(await within(dialog).findByRole("button", { name: "Actions for Checkout assistant usage" }));
    await user.click(await screen.findByRole("menuitem", { name: "Change" }));
    await more(user, change);
    expect(within(change).getByRole("textbox", { name: "Title" })).toHaveValue("Usage");
  });

  it("says before a change or a new address that a link from before then shows which project uses which model", async () => {
    const old = sharedLink({ project: null, detailed: false });
    const { user, dialog, list } = await start([old], `/orgs/${ORG}/analytics?${PERIOD}`);
    await user.click(within(list).getByRole("button", { name: "Actions for October spend" }));
    await user.click(await screen.findByRole("menuitem", { name: "New address" }));
    const question = await screen.findByRole("alertdialog", { name: "Give it a new address?" });
    expect(question).toHaveTextContent("The page then also shows which project uses which model and each member's usage day by day.");
    await user.click(within(question).getByRole("button", { name: "Cancel" }));
    const group = { ...PART, name: "Checkout", number: 1, groups: [{ ...PART, key: "openai/gpt-5.6", name: "GPT-5.6" }] };
    on("GET", `${LINKS}/:link/preview`, sharedView({ project: null, splits: [{ ...SPLIT, groups: [group] }] as never }));
    await user.click(within(dialog).getByRole("button", { name: "Actions for October spend" }));
    await user.click(await screen.findByRole("menuitem", { name: "Change" }));
    const line = "Once you save a change, the page also shows";
    expect(await screen.findByText(`${line} which project uses which model and each member's usage day by day.`)).toBeInTheDocument();
    await more(user, dialog);
    await user.click(within(dialog).getByRole("checkbox", { name: "Models" }));
    expect(screen.getByText(`${line} each member's usage day by day.`)).toBeInTheDocument();
    await user.click(within(dialog).getByRole("checkbox", { name: "Members" }));
    expect(screen.queryByText(new RegExp(line))).not.toBeInTheDocument();
    on("PATCH", `${LINKS}/:link`, old);
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", `${LINKS}/:link`)[0]?.body).toEqual({ leave_out: ["model", "member"] }));
  });

  it("names each part an old link gains, and none for one that stays or has none to gain", () => {
    const old = { kind: "analytics", project: "proj_checkout", detailed: false };
    expect(gains(old, [])).toBe("each member's usage day by day and each key's usage day by day");
    expect(gains(old, ["member", "key"])).toBeUndefined();
    expect(gains({ ...old, detailed: true }, [])).toBeUndefined();
    expect(gains({ ...old, kind: "budget" }, [])).toBeUndefined();
    expect(gains({ ...old, kind: "member", project: null }, [])).toBe("which project uses which model");
  });

  it("promises nothing for the new address of an old link with fixed numbers", async () => {
    const { user, list } = await start([sharedLink({ detailed: false, live: false })]);
    await user.click(within(list).getByRole("button", { name: "Actions for October spend" }));
    await user.click(await screen.findByRole("menuitem", { name: "New address" }));
    expect(await screen.findByRole("alertdialog", { name: "Give it a new address?" })).not.toHaveTextContent("The page then also shows");
  });

  it("says so of an old link with fixed numbers only once it takes new ones", async () => {
    const { user, dialog, list } = await start(
      [sharedLink({ project: null, detailed: false, live: false, days: null, from: "2026-10-13", to: "2026-10-14" })],
      `/orgs/${ORG}/analytics?${PERIOD}`,
    );
    await user.click(within(list).getByRole("button", { name: "Actions for October spend" }));
    await user.click(await screen.findByRole("menuitem", { name: "Change" }));
    expect(await within(dialog).findByText(/^What the other person sees: October spend/)).toBeInTheDocument();
    expect(screen.queryByText(/Once you save a change/)).not.toBeInTheDocument();
    await more(user, dialog);
    await choose(user, dialog, "Numbers", /^Always the last/);
    expect(screen.getByText(/Once you save a change, the page also shows which project uses which model/)).toBeInTheDocument();
  });

  it("gives one from before addresses were kept a new one, and says what that ends", async () => {
    const { user, list } = await start([sharedLink({ can_copy: false })]);
    on("POST", `${LINKS}/:link/renew`, { link: sharedLink(), url: `${SHARE_URL}-new` });
    expect(within(list).queryByRole("button", { name: /^Copy the link/ })).not.toBeInTheDocument();
    await user.click(within(list).getByRole("button", { name: "New address" }));
    const question = await screen.findByRole("alertdialog", { name: "Give it a new address?" });
    expect(question).toHaveTextContent("The old address of October spend stops working at once");
    await user.click(within(question).getByRole("button", { name: "Copy new address" }));
    expect(await notifications().findByText("New address copied; the old one no longer works")).toBeInTheDocument();
    expect(await navigator.clipboard.readText()).toBe(`${SHARE_URL}-new`);
  });
});

describe("the address in hand", () => {
  it("follows the link's new address, and is let go when the link ends or changes", async () => {
    signedIn();
    projectData();
    usageApi();
    policy("anyone", null);
    sharing();
    on("GET", `${LINKS}/:link/preview`, sharedView());
    on("POST", `${LINKS}/:link/renew`, { link: sharedLink({ id: "shl_new0" }), url: `${SHARE_URL}-new` });
    on("PATCH", `${LINKS}/:link`, sharedLink({ id: "shl_new0" }));
    on("DELETE", `${LINKS}/:link`, undefined);
    const { user, dialog } = await openWindow(projectPath(`analytics?${PERIOD}`));
    const act = async (name: string) => {
      await user.click(within(dialog).getAllByRole("button", { name: "Actions for Checkout assistant usage" })[0] as HTMLElement);
      await user.click(await screen.findByRole("menuitem", { name }));
    };
    await user.click(copyLink(dialog));
    await within(dialog).findByRole("grid", { name: "Links to this page" });

    await act("New address");
    await user.click(await screen.findByRole("button", { name: "Copy new address" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    await user.click(copyLink(dialog));
    await waitFor(async () => expect(await navigator.clipboard.readText()).toBe(`${SHARE_URL}-new`));
    expect(requests("POST", LINKS), "the same link").toHaveLength(1);

    await act("Revoke");
    await user.click(await screen.findByRole("button", { name: "Revoke link" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    await user.click(copyLink(dialog));
    await waitFor(() => expect(requests("POST", LINKS), "a link that works").toHaveLength(2));
  });
});

describe("defaultTitle", () => {
  it("names what the link shows, or only its kind when the name is hidden", () => {
    expect(defaultTitle("budget", "Checkout", true)).toBe("Budgets");
    expect(defaultTitle("project_card", "Checkout", true)).toBe("Project summary");
    expect(defaultTitle("analytics", "Northwind", false)).toBe("Northwind usage");
  });
});

describe("lastDays", () => {
  it("ends today in the install's zone, and counts today", () => {
    setFormatTimeZone("UTC");
    expect(lastDays(30, new Date("2026-10-14T23:30:00Z"))).toEqual({ from: "2026-09-15", to: "2026-10-14" });
    expect(lastDays(1, new Date("2026-10-14T00:00:00Z"))).toEqual({ from: "2026-10-14", to: "2026-10-14" });
    setFormatTimeZone("Europe/Berlin");
    expect(lastDays(1, new Date("2026-07-14T22:30:00Z"))).toEqual({ from: "2026-07-15", to: "2026-07-15" });
    expect(lastDays(7, new Date("2026-01-14T23:30:00Z"))).toEqual({ from: "2026-01-09", to: "2026-01-15" });
    setFormatTimeZone(undefined);
  });
});
