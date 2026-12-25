import { readFileSync } from "node:fs";
import { act, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ORG, PROJECT, signedIn } from "~/test/fixtures";
import { OLDER_MAC_APP, olderMacApp } from "~/test/fixtures/older-mac-app";
import { defined } from "~/test/defined";
import { builtMenu } from "~/test/phone";
import { renderApp } from "~/test/render";

const read = (path: string) => readFileSync(new URL(path, import.meta.url), "utf8");

// From the generated route tree, so a new page is walked without being listed here. The pages outside the console's frame have no sidebar.
const tree = read("../routeTree.gen.ts");
const KAESO_CSS = read("../../../../packages/ui/src/styles/kaeso.css");
const byFullPath = tree.slice(tree.indexOf("export interface FileRoutesByFullPath {"));
const ROUTES = [...byFullPath.slice(0, byFullPath.indexOf("\n}")).matchAll(/^ {2}'(\/[^']*)': typeof App/gm)]
  .map((m) => m[1] ?? "")
  .filter((path) => path !== "/$")
  .map((path) =>
    path
      .replace("$instanceOrg", ORG)
      .replace("$org", ORG)
      .replace("$project", PROJECT)
      .replace("$view", "cost")
      .replace(/\$\w+/, "one")
      .replace(/(.)\/$/, "$1"),
  );

// Older apps for Mac style the sidebar with rules built into the app, which no release of the console can change.
const OLD_RULES = [...OLDER_MAC_APP.replace(/\/\*[\s\S]*?\*\//g, "").matchAll(/([^{}]+)\{([^{}]*)\}/g)].map(([, selector = "", body = ""]) => ({
  selector: selector.trim(),
  body,
}));
const matching = (part: string) => OLD_RULES.filter((r) => r.body.includes(part)).flatMap((r) => [...document.querySelectorAll<HTMLElement>(r.selector)]);

const rail = () => defined(document.querySelector<HTMLElement>("[data-sidebar-rail]"));
const panel = () => defined(document.querySelector<HTMLElement>("[data-sidebar-panel]"));
const marked = (part: HTMLElement) => [...part.querySelectorAll("[aria-current]")].map((el) => el.textContent);

describe("the sidebar on every page of the console", () => {
  afterEach(() => {
    document.documentElement.removeAttribute("data-shell");
    document.documentElement.removeAttribute("data-shell-sidebar");
    vi.restoreAllMocks();
  });

  it("marks one area of the rail and one page of its panel, and stays whole in the older apps for Mac", async () => {
    signedIn();
    document.documentElement.setAttribute("data-shell", "macos");
    const { router } = await renderApp(`/orgs/${ORG}`);
    await screen.findByRole("navigation", { name: "Console" });
    expect(new Set(ROUTES).size).toBeGreaterThan(50);
    const wrong: Record<string, unknown> = {};
    for (const route of new Set(ROUTES)) {
      await act(() => router.navigate({ href: route }));
      await waitFor(() => expect(router.state.status).toBe("idle"));
      await waitFor(() => expect(panel().querySelector("a")).not.toBeNull());
      const found = {
        areas: marked(rail()).length,
        pages: marked(panel()).length === 1,
        // What those apps hide is only what they bring themselves.
        hidden: matching("display: none").every((el) =>
          el.matches("[data-sidebar-collapse], [data-sidebar-expand], [data-phone-bar] button[aria-haspopup=dialog]"),
        ),
        padded: matching("gap: 0").length,
        // Their Hide Sidebar presses this button.
        toggles: document.querySelectorAll("[data-sidebar-root] [data-sidebar-collapse]").length,
      };
      if (JSON.stringify(found) !== JSON.stringify({ areas: 1, pages: true, hidden: true, padded: 0, toggles: 1 }))
        wrong[route] = { ...found, at: marked(rail()) };
    }
    expect(wrong).toEqual({});
  }, 120_000);

  it("stays whole in their narrow windows, whose navigation opens over the page", async () => {
    const real = window.matchMedia.bind(window);
    vi.spyOn(window, "matchMedia").mockImplementation((query) => real(query.includes("1024") ? "(max-width: 1px)" : query));
    signedIn();
    document.documentElement.setAttribute("data-shell", "macos");
    const { user } = await renderApp(`/orgs/${ORG}`);
    await screen.findByRole("main");
    // No sidebar is drawn until it is asked for, and those apps still know the console by its frame.
    expect(document.querySelector("[data-sidebar-root]")).toBeNull();
    const app = olderMacApp();
    expect(app.sendFrame()).toMatchObject({ present: true, collapsed: false, width: 0 });
    // Built and waiting beside the screen, the menu is nothing open, or those apps would never update themselves.
    await builtMenu();
    expect(app.busyCheck()).toBe(false);
    await user.click(defined(document.querySelector<HTMLElement>("[data-phone-bar] button[aria-haspopup=dialog]")));
    const sheet = await waitFor(() => defined(document.querySelector<HTMLElement>("[data-nav-sheet]")));
    await waitFor(() => expect(sheet.querySelector("[data-sidebar-collapse]")).not.toBeNull());
    expect(app.busyCheck()).toBe(true);
    expect(matching("gap: 0")).toHaveLength(0);
  });

  it("hides and shows the panel through the button the older apps for Mac press, and tells them which it is", async () => {
    signedIn();
    document.documentElement.setAttribute("data-shell", "macos");
    document.documentElement.setAttribute("data-shell-sidebar", "glass");
    await renderApp(`/settings/orgs/${ORG}/members`);
    await screen.findByRole("navigation", { name: "Settings" });
    await waitFor(() => expect(within(panel()).getByRole("link", { name: "Members" })).toHaveAttribute("aria-current", "page"));
    const app = olderMacApp();
    expect(app.sendFrame()).toMatchObject({ present: true, collapsed: false });
    act(() => app.toggleSidebar());
    expect(panel()).toHaveAttribute("data-panel-hidden");
    expect(app.sendFrame()).toMatchObject({ present: true, collapsed: true });
    expect(within(rail()).getByRole("link", { name: "Organization settings" })).toHaveAttribute("aria-current");
    act(() => app.toggleSidebar());
    expect(panel()).not.toHaveAttribute("data-panel-hidden");
    expect(app.sendFrame()).toMatchObject({ collapsed: false });
  });

  it("answers every rule by which the older apps for Mac move the sidebar's edges in the glass style", async () => {
    signedIn();
    document.documentElement.setAttribute("data-shell", "macos");
    document.documentElement.setAttribute("data-shell-sidebar", "glass");
    await renderApp(`/orgs/${ORG}`);
    await screen.findByRole("navigation", { name: "Console" });
    const theirs = OLD_RULES.filter((r) => /padding-(left|right|bottom)/.test(r.body) && document.querySelector(r.selector)?.matches("[data-sidebar-root]"));
    expect(theirs).not.toHaveLength(0);
    // Our answers, each with the elements it reaches: they win by !important, which none of theirs has there.
    const answers = [...KAESO_CSS.matchAll(/(:root\[data-shell-sidebar="glass"\]:not\(\[data-shell-rail\]\)) \{([\s\S]*?)\n\}/g)].flatMap(
      ([, root = "", block = ""]) =>
        [...block.matchAll(/& ([^{]+) \{([^}]*)\}/g)].map(([, selector = "", body = ""]) => ({ body, selector: `${root} ${selector}` })),
    );
    const answered = (declaration: RegExp) => answers.filter((a) => declaration.test(a.body)).flatMap((a) => [...document.querySelectorAll(a.selector)]);
    const root = document.querySelector(".sidebar-motion [data-sidebar-root]");
    expect(theirs.some((r) => /padding-\w+: [^;]*!important/.test(r.body))).toBe(false);
    for (const side of ["left", "right", "bottom"]) expect(answered(new RegExp(`padding-${side}: \\d+(px)? !important`))).toEqual([root]);
    expect(answered(/visibility: hidden/)).toEqual([]);
    // Hidden, the panel is out of the pane, which is as wide as the rail and its room.
    act(() => olderMacApp().toggleSidebar());
    expect(answered(/min-width: 68px !important/)).toEqual([document.querySelector(".sidebar-motion")]);
    expect(answered(/visibility: hidden !important/)).toEqual([panel()]);
    // The coming app brings a rail of its own measure and answers for itself.
    document.documentElement.setAttribute("data-shell-rail", "");
    expect(answered(/important/)).toEqual([]);
    document.documentElement.removeAttribute("data-shell-rail");
  });
});
