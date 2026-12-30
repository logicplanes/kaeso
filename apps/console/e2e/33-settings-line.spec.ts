import { readFileSync } from "node:fs";
import type { Browser, Page } from "@playwright/test";
import { ROUTES, signIn, urls, type Ids, type Owner } from "./phone-width";
import { FIRST_PROJECT, expect, test } from "./support";

// Every settings page begins with one line, a heading or a choice, over its first card, and every card has such a line.
// Read from the generated route tree, so a new page is walked without being listed here.

// About is drawn like a colophon and has no lines; an agent and an alias need one that exists.
const APART = /\/about$|\$agent|\$alias/;
const PAGES = ROUTES.filter((r) => (r.startsWith("/settings/") || r.endsWith("/settings")) && !APART.test(r));
// What the app for Mac tells the page, and what it adds to its styles; the window's bar is the app's own.
const IN_THE_APP = `(() => {
  Object.defineProperty(window, "kaesoShell", { value: Object.freeze({ platform: "macos", version: "1.0.0", post: () => {}, appearance: { sidebar: "translucent", transparency: 0.5, styles: ["translucent", "solid"] }, updates: { automatic: true, version: "1.0.0" } }) });
  const css = ${JSON.stringify(readFileSync(new URL("../../desktop/Kaeso/Web/shell.css", import.meta.url), "utf8"))};
  const dress = () => {
    const root = document.documentElement;
    if (!root) return false;
    for (const [name, value] of [["", "macos"], ["-rail", ""], ["-beside", ""], ["-sidebar", "translucent"]]) root.setAttribute("data-shell" + name, value);
    for (const [name, value] of [["titlebar", 52], ["leading", 196], ["rail", 52], ["inset", 8], ["corner", 18]]) root.style.setProperty("--k-shell-" + name, value + "px");
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(css);
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
    return true;
  };
  if (!dress()) {
    const seen = new MutationObserver(() => dress() && seen.disconnect());
    seen.observe(document, { childList: true, subtree: true });
  }
})()`;
const WINDOWS = {
  "the app for Mac": { viewport: { width: 1180, height: 820 }, app: true },
  "the browser": { viewport: { width: 1440, height: 900 }, app: false },
  "a phone": { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, app: false },
};

interface Line {
  words: string;
  /** The middle of its words, or of its first pill, under the bar or the page's title. */
  middle: number;
  /** The middle of its lowest row of controls: a phone breaks a line of many into two. */
  low: number;
  left: number;
  action: { middle: number; right: number } | null;
}
interface Seen {
  title: string;
  lines: Line[];
  cards: { what: string; top: number; left: number; right: number; height: number; line: number; empty: boolean }[];
  /** From the end of a section to the middle of the next one's heading. */
  between: number[];
  head: { ink: number; end: number; next: number } | null;
}

// A string: the e2e tsconfig has no DOM types. What is measured is what is drawn: words and buttons, not the boxes round them.
const LOOK = `(() => {
  const body = document.querySelector("[data-frame-body]");
  const column = body.querySelector(".settings-column");
  const title = document.querySelector("h1");
  const heading = column.querySelector("[data-settings-head] h1");
  const bar = document.querySelector("[data-page-bar]");
  const start = bar ? bar.getBoundingClientRect().bottom : heading && getComputedStyle(heading).position !== "fixed" ? heading.getBoundingClientRect().bottom : body.getBoundingClientRect().top;
  const words = (el) => {
    const range = document.createRange();
    range.selectNodeContents(el);
    return range.getBoundingClientRect();
  };
  const middle = (r) => r.top + r.height / 2 - start;
  // The letter in place of somebody's picture counts by the tile it stands on.
  const tiled = (el) => {
    const r = el.getBoundingClientRect();
    return Math.abs(r.width - r.height) < 1 && getComputedStyle(el).backgroundColor !== "rgba(0, 0, 0, 0)" ? r : words(el);
  };
  const inked = (list) => {
    const leaves = [...list.querySelectorAll("*")].filter((e) => e.matches("img, svg, [role=checkbox]") || (!e.childElementCount && e.textContent.trim())).map((e) => (e.matches("img, svg") ? e.getBoundingClientRect() : e.matches("[role=checkbox]") ? (e.firstElementChild ?? e).getBoundingClientRect() : tiled(e))).filter((r) => r.width > 2);
    return { left: Math.min(...leaves.map((r) => r.left)), right: Math.max(...leaves.map((r) => r.right)), height: 0 };
  };
  // A button without a frame shows its words alone.
  const drawn = (el) => (getComputedStyle(el).backgroundColor === "rgba(0, 0, 0, 0)" && getComputedStyle(el).boxShadow === "none" ? words(el) : el.getBoundingClientRect());
  const lines = [...column.querySelectorAll("[data-settings-line]")].filter((l) => l.getClientRects().length);
  const seen = lines.map((l) => {
    const heading = l.querySelector("h2");
    const controls = [...l.querySelectorAll("button, a, input")].filter((c) => c.getClientRects().length);
    const own = heading ? words(heading) : controls[0].getBoundingClientRect();
    // A choice's own pills and filters begin a line; what adds to the page stands at its end.
    const end = heading ? controls.at(-1) : [...l.querySelectorAll(":scope > div:last-child:not(:first-child) :is(button, a)")].pop();
    return {
      words: (heading ?? l).textContent.trim(),
      middle: middle(own),
      low: Math.max(middle(own), ...controls.map((c) => middle(c.getBoundingClientRect()))),
      left: heading || !controls[0].matches("input") ? own.left : l.getBoundingClientRect().left,
      action: end ? { middle: middle(end.getBoundingClientRect()), right: drawn(end).right } : null,
    };
  });
  const CARD = "[data-framed], [role=grid], [role=table], table";
  const over = (card) => {
    for (let at = card; at && at !== column; at = at.parentElement)
      for (let up = at.previousElementSibling; up; up = up.previousElementSibling) {
        const line = up.matches("[data-settings-line]") ? up : [...up.querySelectorAll("[data-settings-line]")].pop();
        if (line && lines.includes(line)) return lines.indexOf(line);
        if (up.matches("[data-settings-top]")) return -2;
      }
    return -1;
  };
  const cards = [...column.querySelectorAll(CARD)].filter((c) => c.getClientRects().length && !c.parentElement.closest(CARD)).map((c) => {
    // A phone's list runs from edge to edge, so there its words count.
    const r = getComputedStyle(c).backgroundColor === "rgba(0, 0, 0, 0)" ? inked(c) : c.getBoundingClientRect();
    return { what: (c.getAttribute("aria-label") ?? c.textContent).trim().slice(0, 40), top: c.getBoundingClientRect().top - start, left: r.left, right: r.right, height: r.height, line: over(c), empty: c.matches("[data-framed]") && !!c.querySelector("h2") && !c.querySelector("[data-settings-line]") };
  });
  const between = lines.flatMap((l, i) => {
    const section = l.closest("section");
    const before = section && section.firstElementChild === l && section.previousElementSibling;
    return before && before.matches("section") ? [seen[i].middle + start - before.getBoundingClientRect().bottom] : [];
  });
  const top = column.querySelector("[data-settings-top]");
  let head = null;
  if (top) {
    const version = [...top.querySelectorAll("p span")].find((s) => /\\d/.test(s.textContent) && !s.classList.contains("sr-only"));
    const probe = document.createElement("span");
    probe.style.cssText = "display:inline-block;width:0;height:0";
    version.prepend(probe);
    const baseline = probe.getBoundingClientRect().bottom;
    probe.remove();
    const pen = document.createElement("canvas").getContext("2d");
    pen.font = getComputedStyle(version).font;
    const texts = [...top.querySelectorAll("p + div *")].filter((e) => e.childElementCount === 0 && e.textContent.trim());
    head = { ink: baseline - pen.measureText("0").actualBoundingBoxAscent - start, end: Math.max(...texts.map((t) => words(t).bottom), ...[...top.querySelectorAll("button")].map((b) => b.getBoundingClientRect().bottom)) - start, next: seen.length ? seen[0].middle : 0 };
  }
  return { title: title.textContent.trim(), lines: seen, cards, between, head };
})()`;

/** An organization with nothing in it but its first project, for the pages that are still empty. */
async function emptyOrg(browser: Browser, owner: Owner): Promise<Ids> {
  const context = await browser.newContext();
  try {
    await context.addCookies(owner.cookies);
    const page = await context.newPage();
    await page.goto("/");
    const headers = { origin: new URL(page.url()).origin };
    const made = await page.request.post("/platform/v1/me/orgs", { headers, data: { name: "Quiet Harbor" } });
    expect(made.ok(), await made.text()).toBe(true);
    const { data } = (await (await page.request.get("/platform/v1/me/memberships")).json()) as { data: { org_id: string; org_name: string }[] };
    const org = data.find((m) => m.org_name === "Quiet Harbor")?.org_id ?? "";
    const project = await page.request.post(`/platform/v1/orgs/${org}/projects`, { headers, data: { name: FIRST_PROJECT } });
    expect(project.ok(), await project.text()).toBe(true);
    return { org, project: ((await project.json()) as { id: string }).id, share: "" };
  } finally {
    await context.close();
  }
}

/** What stands on a settings page; nothing where the address leads to a page outside the settings. */
async function look(page: Page, path: string): Promise<Seen | null> {
  await page.goto(path);
  await expect(page.getByRole("heading", { level: 1 }).first(), path).toBeAttached();
  await expect(page.locator("[aria-busy=true]"), path).toHaveCount(0, { timeout: 20_000 });
  if (!/\/settings(\/|$)/.test(new URL(page.url()).pathname)) return null;
  await page
    .locator("[data-settings-line], [data-settings-top]")
    .first()
    .waitFor({ timeout: 10_000 })
    .catch(() => undefined);
  await page.evaluate("document.fonts.ready.then(() => null)");
  return page.evaluate<Seen>(LOOK);
}

test.describe("the first line of a settings page", () => {
  let paths: string[] = [];
  let owner: Owner = { ids: { org: "", project: "", share: "" }, cookies: [] };

  test.beforeAll(async ({ browser }) => {
    owner = await signIn(browser);
    const quiet = await emptyOrg(browser, owner);
    const empty = PAGES.filter((r) => r.includes("$org")).flatMap((r) => urls(r, quiet));
    paths = [...new Set([...PAGES.flatMap((r) => urls(r, owner.ids)), ...empty])];
    expect(paths.length, "the settings pages the route tree names").toBeGreaterThan(40);
  });

  for (const [where, { app, ...window }] of Object.entries(WINDOWS))
    test(`and everything under it stands the same on every page in ${where}`, async ({ browser }) => {
      test.setTimeout(300_000);
      const context = await browser.newContext({ ...window, reducedMotion: "reduce", bypassCSP: true });
      await context.addCookies(owner.cookies);
      if (app) await context.addInitScript({ content: IN_THE_APP });
      const page = await context.newPage();
      const wrong: string[] = [];
      // What the first page that has it measures, and which page that was.
      const first: Record<string, { is: number; on: string }> = {};
      const same = (what: string, is: number, on: string, most = 1) => {
        const as = (first[what] ??= { is, on });
        if (Math.abs(as.is - is) > most) wrong.push(`${on}: ${what} is ${is.toFixed(1)}px, on ${as.on} ${as.is.toFixed(1)}px`);
      };
      for (const path of paths) {
        // The app's own page has nothing to show outside it.
        if (path.endsWith("/account/desktop") && !app) continue;
        const seen = await look(page, path);
        if (!seen) continue;
        const { title, lines, cards, between, head } = seen;
        const [line] = lines;
        if (!line) {
          wrong.push(`${path}: begins with no line`);
          continue;
        }
        if (!head) same("from the bar to the middle of the first line", line.middle, path);
        for (const l of lines) {
          if (l.words === title) wrong.push(`${path}: a heading says "${title}", the page's title, again`);
          if (l.action) same(`from the middle of a line to its action's`, l.action.middle - l.middle, path);
          if (l.action && cards[0]) same("from a line's action to the edge of the cards", cards[0].right - l.action.right, path);
          if (cards[0]) same("from the edge of the cards to a line's beginning", l.left - cards[0].left, path);
        }
        for (const gap of between) same("from a section to the next one's heading", gap, path);
        cards.forEach((card, i) => {
          const over = lines[card.line];
          if (!over) return void wrong.push(`${path}: the card "${card.what}" has no heading`);
          // A second card under the same heading, or one under a notice, stands lower.
          const directly = !cards.slice(0, i).some((c) => c.line === card.line) && !path.includes("notifications") && !path.includes("invites");
          if (directly) same("from a line to its card", card.top - over.low, path);
          if (card.empty) same("the height of an empty card", card.height, path);
        });
        if (head) {
          const plain = first["from the bar to the middle of the first line"]?.is ?? 0;
          if (head.ink < plain + 8) wrong.push(`${path}: its head has ${head.ink.toFixed(1)}px over it, hardly more than a plain line`);
          const gap = first["from a section to the next one's heading"]?.is ?? 0;
          if (Math.abs(head.next - head.end - gap) > 5)
            wrong.push(`${path}: ${(head.next - head.end).toFixed(1)}px from its head to the next heading, ${gap}px between sections`);
        }
      }
      await context.close();
      expect(wrong).toEqual([]);
    });
});
