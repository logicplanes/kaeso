import { afterEach, beforeAll, describe, expect, it, onTestFinished, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryHistory, RouterProvider } from "@tanstack/react-router";
import { highlight, LinkProvider, ThemeProvider } from "@logicplanes/kaeso-ui";
import { LOCALE_STORAGE_KEY } from "~/i18n/locales";
import { loadPage } from "~/page/load";
import { createDocsRouter } from "~/router";
import { RouterLink } from "~/shell/router-link";
import { listenForSearchKey, setSearchOpen } from "~/shell/search-store";
import { loadLocaleData } from "~/site/data";

const searchIndex = vi.hoisted(() => ({ hold: null as Promise<void> | null }));
const built = vi.hoisted(() => ({ stars: null as number | null }));

vi.mock("~/site/data", async (importOriginal) => {
  const actual = await importOriginal<typeof import("~/site/data")>();
  return {
    ...actual,
    loadLocaleData: async (locale: Parameters<typeof actual.loadLocaleData>[0]) => {
      const data = await actual.loadLocaleData(locale);
      return { ...data, site: { ...data.site, stars: built.stars } };
    },
    loadSearchIndex: async (locale: Parameters<typeof actual.loadSearchIndex>[0]) => {
      await searchIndex.hold;
      return actual.loadSearchIndex(locale);
    },
  };
});

// A page loads its menus after its text, and colours its code once the highlighter has compiled the languages. The first time, that blocks the
// thread for longer than most tests here take, and started by one test, it would count against the next.
beforeAll(async () => {
  await import("~/shell/menus");
  const { content } = await loadPage((await loadLocaleData("en")).site, "/guides/keys-and-limits");
  for (const block of content.blocks) {
    const shown = block.t === "code" ? [block] : block.t === "codegroup" ? block.tabs : [];
    for (const { code, lang } of shown) await highlight(code, lang);
  }
});

let stopListening: () => void = () => undefined;

afterEach(() => {
  stopListening();
  localStorage.clear();
  built.stars = null;
  searchIndex.hold = null;
  setSearchOpen(false);
});

function holdSearch() {
  let release: () => void = () => undefined;
  searchIndex.hold = new Promise<void>((resolve) => (release = resolve));
  return release;
}

function phoneBar() {
  const bar = document.querySelector<HTMLElement>("[data-phone-bar]");
  if (!bar) throw new Error("the page has no phone bar");
  return within(bar);
}

async function themeChoice() {
  const theme = await screen.findByRole("radiogroup", { name: "Theme" });
  return within(theme)
    .getAllByRole("radio")
    .find((r) => (r as HTMLInputElement).checked || r.getAttribute("aria-checked") === "true")
    ?.getAttribute("aria-label");
}

function app(path: string) {
  stopListening();
  stopListening = listenForSearchKey();
  const history = createMemoryHistory({ initialEntries: [path] });
  const router = createDocsRouter(history);
  render(
    <ThemeProvider>
      <LinkProvider component={RouterLink}>
        <RouterProvider router={router} />
      </LinkProvider>
    </ThemeProvider>,
  );
  return router;
}

describe("the site", () => {
  it("opens a page with its title, description, sidebar and footer", async () => {
    app("/guides/keys-and-limits");
    expect(await screen.findByRole("heading", { level: 1, name: "Keys and limits" })).toBeInTheDocument();
    expect(screen.getByText("Create a key for an app and keep its spending inside a budget.")).toBeInTheDocument();
    const nav = screen.getByRole("navigation", { name: "Documentation" });
    expect(within(nav).getByRole("link", { name: "Keys and limits" })).toHaveAttribute("aria-current", "page");
    expect(screen.getAllByRole("link", { current: "page" }).map((link) => link.textContent)).toEqual(["Keys and limits"]);
    expect(within(nav).getByRole("link", { name: "Changelog" })).toHaveAttribute("href", "https://kaeso.app/changelog");
    const legal = screen.getByRole("navigation", { name: "Legal" });
    expect(within(legal).getByRole("link", { name: /^Legal notice/ })).toHaveAttribute("href", "https://kaeso.app/impressum");
    expect(within(legal).getByRole("link", { name: /^Privacy/ })).toHaveAttribute("href", "https://kaeso.app/datenschutz");
    expect(screen.getByRole("link", { name: /Edit on GitHub/ })).toHaveAttribute(
      "href",
      "https://github.com/logicplanes/kaeso/edit/dev/apps/docs/e2e/fixtures/content/en/guides/keys-and-limits.md",
    );
    const steps = screen.getByRole("navigation", { name: "Previous and next page" });
    expect(within(steps).getByRole("link", { name: "Next: Provider keys" })).toHaveAttribute("href", "/guides/provider-keys");
    await waitFor(() => expect(document.title).toBe("Keys and limits · Kaeso documentation"));
  });

  it("keeps the group one leaves open while pages are chosen from the list, and closes it again by its heading", async () => {
    const user = userEvent.setup();
    const router = app("/guides/keys-and-limits");
    const nav = within(await screen.findByRole("navigation", { name: "Documentation" }));
    await user.click(nav.getByRole("button", { name: "Reference" }));
    await user.click(await nav.findByRole("link", { name: "Models" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/reference/models"));
    expect(nav.getByRole("link", { name: "Models" })).toHaveAttribute("aria-current", "page");
    expect(nav.getByRole("button", { name: "Guides" })).toHaveAttribute("aria-expanded", "true");
    await user.click(nav.getByRole("button", { name: "Guides" }));
    expect(nav.getByRole("button", { name: "Guides" })).toHaveAttribute("aria-expanded", "false");
  });

  it("leads back to where a page had been read, also where the address names a heading", async () => {
    history.replaceState(null, "", "#limits");
    onTestFinished(() => history.replaceState(null, "", "/"));
    const router = app("/guides/keys-and-limits#limits");
    const read = () => document.querySelector("[data-frame-body]") as HTMLElement;
    await screen.findByRole("heading", { level: 1, name: "Keys and limits" });
    read().scrollTop = 320;
    fireEvent.scroll(read());
    await router.navigate({ to: "/guides/provider-keys" });
    await screen.findByRole("heading", { level: 1, name: "Provider keys" });
    expect(read().scrollTop).toBe(0);
    const shown = vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(function (this: Element) {
      read().scrollTop = 900;
    });
    onTestFinished(() => shown.mockRestore());
    router.history.back();
    await screen.findByRole("heading", { level: 1, name: "Keys and limits" });
    await waitFor(() => expect(read().scrollTop).toBe(320));
  });

  // Two whole pages and two menus, where most tests here draw one page: on a runner six times slower than usual that alone takes close to the usual
  // five seconds. Each wait in it still gives up after one.
  it("opens the same page in another language from the language menu, and remembers the choice", { timeout: 15_000 }, async () => {
    const user = userEvent.setup();
    const router = app("/guides/keys-and-limits");
    await screen.findByRole("heading", { level: 1, name: "Keys and limits" });
    await waitFor(() => expect(screen.getByRole("button", { name: "Language: English" })).toHaveAttribute("aria-expanded", "false"));
    await user.click(screen.getByRole("button", { name: "Language: English" }));
    expect((await screen.findAllByRole("menuitemradio")).map((o) => o.textContent)).toEqual(["English", "Deutsch", "简体中文"]);
    expect(screen.getByRole("menuitemradio", { name: "English" })).toHaveAttribute("aria-checked", "true");
    await user.click(screen.getByRole("menuitemradio", { name: "Deutsch" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/de/guides/keys-and-limits"));
    expect(await screen.findByRole("heading", { level: 1, name: "Schlüssel und Limits" })).toBeInTheDocument();
    expect(screen.getByRole("navigation", { name: "Dokumentation" })).toBeInTheDocument();
    expect(screen.getByRole("navigation", { name: "Rechtliches" })).toBeInTheDocument();
    expect(screen.getByRole("radiogroup", { name: "Design" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Sprache: Deutsch" }));
    expect(await screen.findByRole("menuitemradio", { name: "Deutsch" })).toHaveAttribute("aria-checked", "true");
    await user.keyboard("{Escape}");
    expect(localStorage.getItem(LOCALE_STORAGE_KEY)).toBe("de");
    await waitFor(() => expect(document.documentElement.lang).toBe("de"));
  });

  it("shows the Chinese pages with their own text", async () => {
    app("/zh-CN");
    expect(await screen.findByRole("navigation", { name: "文档" })).toBeInTheDocument();
    expect(screen.getByRole("navigation", { name: "法律信息" })).toBeInTheDocument();
    expect(screen.getByRole("radiogroup", { name: "主题" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "语言：简体中文" })).toBeInTheDocument();
  });

  it("links to Kaeso on GitHub under the changelog, without a count while it is below 100", async () => {
    built.stars = 99;
    app("/");
    const nav = await screen.findByRole("navigation", { name: "Documentation" });
    const links = within(nav).getAllByRole("link");
    const changelog = links.findIndex((link) => link.textContent === "Changelog");
    expect(links[changelog + 1]).toHaveAccessibleName("Star on GitHub");
    expect(links[changelog + 1]).toHaveAttribute("href", "https://github.com/logicplanes/kaeso");
  });

  it("links to GitHub without a count when the build couldn't get one", async () => {
    app("/de");
    const nav = await screen.findByRole("navigation", { name: "Dokumentation" });
    expect(within(nav).getByRole("link", { name: "Stern auf GitHub" })).toHaveAttribute("href", "https://github.com/logicplanes/kaeso");
  });

  it("shows the star count from 100 on, written short", async () => {
    built.stars = 1234;
    app("/");
    const nav = await screen.findByRole("navigation", { name: "Documentation" });
    expect(within(within(nav).getByRole("link", { name: /^Star on GitHub/ })).getByText("1.2K")).toBeInTheDocument();
  });

  it("writes the star count as German does", async () => {
    built.stars = 12_345;
    app("/de");
    const nav = await screen.findByRole("navigation", { name: "Dokumentation" });
    expect(within(within(nav).getByRole("link", { name: /^Stern auf GitHub/ })).getByText("12.345")).toBeInTheDocument();
  });

  it("writes the star count as Chinese does", async () => {
    built.stars = 12_345;
    app("/zh-CN");
    const nav = await screen.findByRole("navigation", { name: "文档" });
    expect(within(within(nav).getByRole("link", { name: /^在 GitHub 上加星标/ })).getByText("1.2万")).toBeInTheDocument();
  });

  it("says when an address has no page, in the frame and in its language", async () => {
    app("/de/nothing-here");
    expect(await screen.findByText("Diese Seite gibt es nicht.")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Zur Startseite" })).toHaveAttribute("href", "/de");
  });
});

describe("previous and next", () => {
  for (const [path, previous, next] of [
    ["/guides/keys-and-limits", ["Previous", "Guides", "Previous: Guides"], ["Next", "Provider keys", "Next: Provider keys"]],
    ["/de/guides/keys-and-limits", ["Zurück", "Anleitungen", "Zurück: Anleitungen"], ["Weiter", "Anbieter-Schlüssel", "Weiter: Anbieter-Schlüssel"]],
    ["/zh-CN/guides/keys-and-limits", ["上一页", "指南", "上一页：指南"], ["下一页", "服务商密钥", "下一页：服务商密钥"]],
  ] as const) {
    it(`shows the label above the title and names the link after both, at ${path}`, async () => {
      app(path);
      const steps = await screen.findByRole("navigation", { name: /Previous and next page|Vorherige und nächste Seite|上一页和下一页/ });
      for (const [label, title, name] of [previous, next]) {
        const link = within(steps).getByRole("link", { name });
        expect(link).toHaveClass("flex", "flex-col");
        expect([...link.children].map((child) => child.textContent)).toEqual([label, title]);
      }
      expect(within(steps).getByRole("link", { name: next[2] })).toHaveClass("items-end", "text-right");
      expect(within(steps).getByRole("link", { name: previous[2] })).toHaveClass("items-start");
    });
  }
});

describe("search", () => {
  it("finds a heading and opens its page there", async () => {
    const user = userEvent.setup();
    const router = app("/");
    await screen.findByRole("heading", { level: 1, name: "Kaeso documentation" });
    await user.click(within(screen.getByRole("navigation", { name: "Documentation" })).getByRole("button", { name: "Search" }));
    const input = await screen.findByPlaceholderText("Search the documentation");
    await user.type(input, "rate");
    await user.click(await screen.findByRole("option", { name: /Rate limits/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/guides/keys-and-limits"));
    expect(router.state.location.hash).toBe("rate-limits");
  });

  it("opens with an empty query each time, without the last search's results", async () => {
    const user = userEvent.setup();
    app("/");
    await screen.findByRole("heading", { level: 1, name: "Kaeso documentation" });
    await user.keyboard("{Control>}k{/Control}");
    await user.type(await screen.findByPlaceholderText("Search the documentation"), "rate");
    expect(await screen.findByRole("option", { name: /Rate limits/ })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByPlaceholderText("Search the documentation")).toBeNull());
    await user.keyboard("{Control>}k{/Control}");
    expect(await screen.findByPlaceholderText("Search the documentation")).toHaveValue("");
    expect(await screen.findByRole("option", { name: /^Kaeso documentation/ })).toBeInTheDocument();
    expect(screen.queryByRole("option", { name: /Rate limits/ })).toBeNull();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByPlaceholderText("Search the documentation")).toBeNull());
  });

  it("opens the search field while its index still loads, keeping everything typed, and shows results once it has", async () => {
    const user = userEvent.setup();
    const release = holdSearch();
    app("/");
    await screen.findByRole("heading", { level: 1, name: "Kaeso documentation" });
    await user.keyboard("{Control>}k{/Control}");
    await user.keyboard("rat");
    await user.keyboard("x{Backspace}");
    const input = await screen.findByPlaceholderText("Search the documentation");
    expect(input).toHaveValue("rat");
    expect(screen.queryByRole("option")).toBeNull();
    release();
    await user.keyboard("e");
    expect(input).toHaveValue("rate");
    expect(await screen.findByRole("option", { name: /Rate limits/ })).toBeInTheDocument();
  });

  it("keeps what is typed in the moment between the search appearing and its field taking focus", async () => {
    const user = userEvent.setup();
    app("/");
    await screen.findByRole("heading", { level: 1, name: "Kaeso documentation" });
    await user.keyboard("{Control>}k{/Control}");
    const input = await screen.findByPlaceholderText("Search the documentation");
    input.blur();
    expect(input).not.toHaveFocus();
    await user.keyboard("ali");
    expect(input).toHaveValue("ali");
    input.focus();
    await user.keyboard("as");
    expect(input).toHaveValue("alias");
    await waitFor(() => expect(screen.getAllByRole("option").map((o) => o.textContent)).toContainEqual(expect.stringMatching(/^Aliases/)));
  });

  it.each([
    ["/de/guides", "Anleitungen", "Rechtliches", "Impressum", "Datenschutz", "https://kaeso.app/de"],
    ["/zh-CN/guides", "指南", "法律信息", "法律声明", "隐私政策", "https://kaeso.app/zh-CN"],
  ])("links the legal notice and the privacy policy in the page's language on %s", async (path, title, label, notice, privacy, site) => {
    app(path);
    await screen.findByRole("heading", { level: 1, name: title });
    const legal = screen.getByRole("navigation", { name: label });
    expect(within(legal).getByRole("link", { name: new RegExp(`^${notice}`) })).toHaveAttribute("href", `${site}/impressum`);
    expect(within(legal).getByRole("link", { name: new RegExp(`^${privacy}`) })).toHaveAttribute("href", `${site}/datenschutz`);
  });

  it("links the legal notice and the privacy policy on a page that doesn't exist", async () => {
    app("/no-such-page");
    await screen.findByRole("heading", { name: "This page doesn't exist." });
    const legal = screen.getByRole("navigation", { name: "Legal" });
    expect(within(legal).getByRole("link", { name: /^Legal notice/ })).toHaveAttribute("href", "https://kaeso.app/impressum");
    expect(within(legal).getByRole("link", { name: /^Privacy/ })).toHaveAttribute("href", "https://kaeso.app/datenschutz");
  });

  it("opens from the phone bar, beside the navigation toggle, in the page's language", async () => {
    const user = userEvent.setup();
    app("/de/guides");
    await screen.findByRole("heading", { level: 1, name: "Anleitungen" });
    const bar = phoneBar();
    expect(bar.getAllByRole("button").map((b) => b.getAttribute("aria-label"))).toEqual(["Suchen", "Navigation öffnen"]);
    expect(bar.getByRole("button", { name: "Suchen" })).toHaveAttribute("aria-haspopup", "dialog");
    await user.click(bar.getByRole("button", { name: "Suchen" }));
    expect(await screen.findByPlaceholderText("Dokumentation durchsuchen")).toHaveFocus();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByPlaceholderText("Dokumentation durchsuchen")).toBeNull());
  });

  it("switches the language from the search", async () => {
    const user = userEvent.setup();
    const router = app("/reference/models");
    await screen.findByRole("heading", { level: 1, name: "Models" });
    await user.keyboard("{Control>}k{/Control}");
    await user.type(await screen.findByPlaceholderText("Search the documentation"), "简体");
    await user.click(await screen.findByRole("option", { name: /简体中文/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/zh-CN/reference/models"));
  });

  it("changes the theme from the search", async () => {
    const user = userEvent.setup();
    app("/");
    await screen.findByRole("heading", { level: 1, name: "Kaeso documentation" });
    await user.click(phoneBar().getByRole("button", { name: "Search" }));
    await user.type(await screen.findByPlaceholderText("Search the documentation"), "dark");
    await user.click(await screen.findByRole("option", { name: "Use the dark theme" }));
    await waitFor(() => expect(document.documentElement).toHaveAttribute("data-theme", "dark"));
    expect(await themeChoice()).toBe("Dark");
    for (const [query, option, label] of [
      ["light", "Use the light theme", "Light"],
      ["system", "Use the system theme", "System"],
    ] as const) {
      await user.click(phoneBar().getByRole("button", { name: "Search" }));
      await user.type(await screen.findByPlaceholderText("Search the documentation"), query);
      await user.click(await screen.findByRole("option", { name: option }));
      expect(await themeChoice()).toBe(label);
    }
  });
});
