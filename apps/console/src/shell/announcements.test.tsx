import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { ORG, signedIn, user as person, whoAmI } from "~/test/fixtures";
import { usageReport } from "~/test/fixtures/instance-account";
import { change } from "~/i18n";
import { queryClient } from "~/query";
import { sessionQuery } from "~/auth/session";
import { noContent, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";

// Whether another tab is there: opening.test.ts has how they find out.
const tabs = vi.hoisted(() => ({ alone: true }));
vi.mock("./opening", () => ({ pageIsOpening: () => Promise.resolve(tabs.alone) }));

const PATH = `/orgs/${ORG}`;
const HASH = "a".repeat(64);
const SMALL = "b".repeat(64);
const RELEASE = { version: "40.5.0", published_at: null, prerelease: false, notes: "", url: "", art: null };
const NOTHING_NEW = { current: "40.5.0", seen: "40.5.0", releases: [], running: RELEASE, updated: false };

const announcement = (title: string, more: Record<string, unknown> = {}) => ({
  id: crypto.randomUUID(),
  title,
  text: `Something **new** in ${title}.`,
  picture: null,
  picture_description: null,
  button: null,
  ...more,
});

function announced(...announcements: ReturnType<typeof announcement>[]) {
  signedIn({ session: whoAmI({ user: who, announcements: announcements.length > 0 }) });
  on("GET", "me/whats-new", NOTHING_NEW);
  on("GET", "me/announcements", { announcements });
  for (const { id } of announcements) on("POST", `me/announcements/${id}/seen`, noContent);
}
/** Somebody else each time: in the life of a page each person is shown them at one opening only. */
let who = person();
const seen = (a: { id: string }) => requests("POST", `me/announcements/${a.id}/seen`);

let missing: string[] = [];
beforeEach(() => {
  who = person({ id: crypto.randomUUID() });
  missing = [];
  tabs.alone = true;
  Element.prototype.scrollTo = () => undefined;
  // Nothing is drawn here, so no picture is ever decoded.
  HTMLImageElement.prototype.decode = function (this: HTMLImageElement) {
    return missing.some((hash) => this.src.endsWith(hash)) ? Promise.reject(new Error("no picture")) : Promise.resolve();
  };
});
afterEach(() => {
  delete window.kaesoShell;
  vi.restoreAllMocks();
});

const settled = () => act(() => new Promise((done) => setTimeout(done, 700)));

describe("an announcement", () => {
  it("shows its picture from this install, its text and one button, and is seen once it is answered", async () => {
    const news = announcement("A good start", {
      text: `Look, a [page](https://kaeso.app/docs).\n\n![The overview](picture:${SMALL})\n\n![Elsewhere](https://example.com/a.png)`,
      picture: HASH,
      picture_description: "A quiet lake",
      button: { label: "Tell us", url: "https://kaeso.app/survey" },
    });
    announced(news);
    const { user } = await renderApp(PATH);
    const dialog = await screen.findByRole("dialog", { name: "A good start" });
    expect(within(dialog).getByRole("img", { name: "A quiet lake" })).toHaveAttribute("src", `/platform/v1/me/announcements/pictures/${HASH}`);
    expect(within(dialog).getByRole("img", { name: "The overview" })).toHaveAttribute("src", `/platform/v1/me/announcements/pictures/${SMALL}`);
    expect(within(dialog).getAllByRole("img"), "a picture from elsewhere is never loaded").toHaveLength(2);
    expect(within(dialog).getByRole("link", { name: /Tell us/ })).toHaveAttribute("href", "https://kaeso.app/survey");
    expect(within(dialog).queryByRole("button", { name: "Next" })).not.toBeInTheDocument();
    expect(seen(news)).toHaveLength(0);
    await user.click(within(dialog).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await waitFor(() => expect(seen(news)).toHaveLength(1));
  });

  it("goes through several with Next; Escape leaves the ones behind for the next opening", async () => {
    const [one, two, three] = [announcement("One"), announcement("Two"), announcement("Three")];
    announced(one, two, three);
    const { user } = await renderApp(PATH);
    const first = await screen.findByRole("dialog", { name: "One" });
    expect(within(first).getByText("1 of 3")).toBeInTheDocument();
    expect(within(first).queryByRole("button", { name: "Close" })).not.toBeInTheDocument();
    await user.click(within(first).getByRole("button", { name: "Next" }));
    await screen.findByRole("dialog", { name: "Two" });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await waitFor(() => expect([one, two, three].map((a) => seen(a).length)).toEqual([1, 1, 0]));
  });

  it("asks nothing when there is none", async () => {
    announced();
    await renderApp(PATH);
    await settled();
    expect(requests("GET", "me/announcements")).toHaveLength(0);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("waits for the next opening behind What's new, also once that is closed", async () => {
    announced(announcement("Later"));
    on("GET", "me/whats-new", { ...NOTHING_NEW, seen: "40.4.0", releases: [RELEASE] });
    on("POST", "me/whats-new/seen", noContent);
    const { user } = await renderApp(PATH);
    const news = await screen.findByRole("dialog", { name: "What's new in Kaeso" });
    on("GET", "me/whats-new", NOTHING_NEW);
    await user.click(within(news).getByRole("button", { name: "Continue" }));
    await waitFor(() => expect(requests("GET", "me/whats-new").length).toBeGreaterThan(1));
    await settled();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("waits behind the usage report's question", async () => {
    announced(announcement("Later"));
    signedIn({ session: whoAmI({ user: who, usage_report_notice: true, announcements: true }) });
    on("GET", "me/whats-new", NOTHING_NEW);
    on("GET", "instance/usage-report", usageReport({ enabled: false, sending: false, notice: true, next_at: null }));
    await renderApp(PATH);
    await screen.findByRole("dialog", { name: "Send Kaeso an anonymous usage report?" });
    expect(requests("GET", "me/announcements")).toHaveLength(0);
  });

  it("comes when an app's window comes back, and not while it stands open", async () => {
    window.kaesoShell = { platform: "macos", post: () => undefined };
    announced();
    await renderApp(PATH);
    const news = announcement("While it was closed");
    on("GET", "me/announcements", { announcements: [news] });
    await act(() => new Promise((done) => setTimeout(done, 100)));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    act(() => void window.dispatchEvent(new CustomEvent("kaeso:shell", { detail: { type: "opened" } })));
    expect(await screen.findByRole("dialog", { name: "While it was closed" })).toBeInTheDocument();
  });

  it("leads with each button to its own page and stays, and the next one begins at its top with the dialog in focus", async () => {
    const [one, two] = ["one", "two"].map((n) => announcement(n, { button: { label: `Button ${n}`, url: `https://example.com/${n}` } })) as [
      ReturnType<typeof announcement>,
      ReturnType<typeof announcement>,
    ];
    announced(one, two);
    const { user } = await renderApp(PATH);
    const dialog = await screen.findByRole("dialog", { name: "one" });
    expect(within(dialog).getByRole("group", { name: "one" }), "the keys scroll the text, and Enter leads nowhere").toHaveFocus();
    const followed: string[] = [];
    const follow = (event: MouseEvent) => {
      event.preventDefault();
      followed.push(String((event.target as Element).closest("a")?.href));
    };
    document.addEventListener("click", follow);
    const top = vi.fn();
    Element.prototype.scrollTo = top;
    await user.click(within(dialog).getByRole("link", { name: /Button one/ }));
    document.removeEventListener("click", follow);
    expect(followed).toEqual(["https://example.com/one"]);
    await settled();
    expect(screen.getByRole("dialog", { name: "one" })).toBeInTheDocument();
    expect(seen(one)).toHaveLength(0);
    await user.click(within(dialog).getByRole("button", { name: "Next" }));
    const next = await screen.findByRole("dialog", { name: "two" });
    expect(within(next).getByRole("group", { name: "two" })).toHaveFocus();
    expect(top).toHaveBeenCalledWith(0, 0);
    expect(within(next).getByRole("link", { name: /Button two/ })).toHaveAttribute("href", "https://example.com/two");
    await waitFor(() => expect(seen(one)).toHaveLength(1));
    expect(seen(two)).toHaveLength(0);
  });

  it("shows without a picture that doesn't come, and says what one in its text shows", async () => {
    const [large, small] = ["c".repeat(64), "d".repeat(64)];
    missing = [large, small];
    announced(announcement("Bare", { picture: large, picture_description: "A quiet lake", text: `Look.\n\n![The overview](picture:${small})` }));
    await renderApp(PATH);
    const dialog = await screen.findByRole("dialog", { name: "Bare" });
    expect(within(dialog).queryByRole("img")).not.toBeInTheDocument();
    expect(within(dialog).getByText("The overview")).toBeInTheDocument();
  });

  it("waits for the next opening once somebody is at work", async () => {
    announced(announcement("Late"));
    let answer = (): void => undefined;
    on("GET", "me/announcements", () => new Promise((resolve) => (answer = () => resolve({ announcements: [announcement("Late")] }))));
    const { user } = await renderApp(PATH);
    await waitFor(() => expect(requests("GET", "me/announcements")).toHaveLength(1));
    await user.keyboard("a");
    answer();
    await settled();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("isn't brought by one that came meanwhile and another language", async () => {
    announced();
    await renderApp(PATH);
    await settled();
    announced(announcement("Meanwhile"));
    await act(() => queryClient.invalidateQueries({ queryKey: sessionQuery.queryKey }));
    expect(queryClient.getQueryData(sessionQuery.queryKey)?.announcements).toBe(true);
    await act(() => change("de"));
    await settled();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(requests("GET", "me/announcements")).toHaveLength(0);
  });

  it("shows none in a tab that is opened beside another", async () => {
    tabs.alone = false;
    announced(announcement("Beside"));
    await renderApp(PATH);
    await waitFor(() => expect(requests("GET", "me/announcements")).toHaveLength(1));
    await settled();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("isn't answered by the second click of two on Next", async () => {
    const [one, two] = [announcement("One"), announcement("Two")];
    announced(one, two);
    const { user } = await renderApp(PATH);
    await screen.findByRole("dialog", { name: "One" });
    await user.click(screen.getByRole("button", { name: "Next" }));
    fireEvent.click(screen.getByRole("button", { name: "Close" }), { detail: 2 });
    expect(screen.getByRole("dialog", { name: "Two" })).toBeInTheDocument();
    await waitFor(() => expect(seen(one)).toHaveLength(1));
    expect(seen(two)).toHaveLength(0);
  });

  it("leaves out a picture that takes too long, and waits for none of the next one's", async () => {
    const [slow, later] = ["e".repeat(64), "f".repeat(64)];
    HTMLImageElement.prototype.decode = () => new Promise(() => undefined);
    announced(
      announcement("Slow", { picture: slow, picture_description: "A quiet lake" }),
      announcement("Behind", { picture: later, picture_description: "Another" }),
    );
    await renderApp(PATH);
    const dialog = await screen.findByRole("dialog", { name: "Slow" }, { timeout: 6000 });
    expect(within(dialog).queryByRole("img")).not.toBeInTheDocument();
  });

  it("offers no button that leads anywhere but to an https page, and its picture has no name when nobody gave it one", async () => {
    announced(announcement("Odd", { picture: HASH, picture_description: null, button: { label: "Go", url: "http://example.com/" } }));
    await renderApp(PATH);
    const dialog = await screen.findByRole("dialog", { name: "Odd" });
    expect(
      within(dialog)
        .getAllByRole("button")
        .map((b) => b.textContent),
    ).toEqual(["Close"]);
    expect(within(dialog).queryByRole("link")).not.toBeInTheDocument();
    expect(within(dialog).getByRole("presentation")).toHaveAttribute("src", `/platform/v1/me/announcements/pictures/${HASH}`);
  });

  it("waits until somebody closes it: a press beside it and its link leave it open and unseen", async () => {
    const only = announcement("Only", { button: { label: "Go", url: "https://example.com/" } });
    announced(only);
    const { user } = await renderApp(PATH);
    const dialog = await screen.findByRole("dialog", { name: "Only" });
    await user.click(within(dialog).getByRole("link", { name: /Go/ }));
    for (const beside of document.querySelectorAll("[data-base-ui-inert], [role=presentation]")) await user.click(beside);
    await user.click(document.body);
    await settled();
    expect(screen.getByRole("dialog", { name: "Only" })).toBeInTheDocument();
    expect(seen(only)).toHaveLength(0);
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await waitFor(() => expect(seen(only)).toHaveLength(1));
  });

  it("is over for this opening when the console goes away while it is being asked for", async () => {
    announced(announcement("Too late"));
    let answer = (): void => undefined;
    on("GET", "me/announcements", () => new Promise((resolve) => (answer = () => resolve({ announcements: [announcement("Too late")] }))));
    await renderApp(PATH);
    await waitFor(() => expect(requests("GET", "me/announcements")).toHaveLength(1));
    cleanup();
    answer();
    await settled();
    await renderApp(PATH);
    await settled();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(requests("GET", "me/announcements"), "nobody asks again").toHaveLength(1);
  });
});
