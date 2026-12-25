import { afterEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useLayoutEffect, useState } from "react";
import { screenOf } from "../../../test/phone.js";
import type { Screen } from "../../../test/screen.js";
import { icons } from "../../icons/vocabulary.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import { AppFrame } from "../app-frame/app-frame.js";
import { Menu } from "../menu/menu.js";
import { PageHeader } from "../page-header/page-header.js";
import { AppSidebar } from "./app-sidebar.js";

vi.mock("../../utils/when-idle.js", () => ({
  whenIdle: (run: () => void) => {
    const timer = setTimeout(run);
    return () => clearTimeout(timer);
  },
}));
await import("../tooltip/tooltip-root.js");
await import("../sidebar/sidebar-menu.js");
await import("./app-sidebar-picker.js");
await import("./app-sidebar-feel.js");

const PROJECTS = [
  { value: "checkout", label: "Checkout assistant" },
  { value: "search", label: "Search ranking" },
];
/** What was on screen at each commit: the page, and whether the panel lay over it. */
let commits: string[] = [];

function Console({ start = "/checkout" }: { start?: string }) {
  const [address, setAddress] = useState(start);
  // The next place's page arrives a moment after it was chosen.
  const go = (next: string) => void setTimeout(() => setAddress(next), 150);
  useLayoutEffect(() => {
    // Read once every effect of this commit has run, as the browser paints it.
    queueMicrotask(() => commits.push(`${address} ${panel()}`));
  }, [address]);
  return (
    <div
      onClick={(e) => {
        const link = (e.target as Element).closest("a");
        if (!link || e.defaultPrevented) return;
        e.preventDefault();
        if (link.pathname !== address) go(link.pathname);
      }}
    >
      <AppSidebar.Provider storageKey="console" hideBelow={1080}>
        <AppFrame
          sidebar={
            <AppSidebar
              aria-label="Console"
              area={address === "/home" ? "home" : "project"}
              page={address}
              rail={
                <AppSidebar.Rail
                  head={
                    <AppSidebar.RailSwitcher avatar={<i />} label="Northwind Labs">
                      <Menu.Item onClick={() => go("/globex")}>Globex</Menu.Item>
                      <Menu.Item>Copy link</Menu.Item>
                    </AppSidebar.RailSwitcher>
                  }
                >
                  <AppSidebar.RailItem icon={icons.home} label="Home" href="/home" area="home" />
                  <AppSidebar.RailItem icon={icons.project} label="Project" href="/checkout" area="project" />
                </AppSidebar.Rail>
              }
              panel={() => (
                <>
                  <AppSidebar.Title
                    picker={{
                      label: "Switch project",
                      placeholder: "Search projects",
                      options: PROJECTS,
                      value: "checkout",
                      onValueChange: (v) => go(`/${v}`),
                      all: { label: "All projects", onSelect: () => go("/projects") },
                    }}
                  >
                    Checkout assistant
                  </AppSidebar.Title>
                  <AppSidebar.Content>
                    <AppSidebar.Section>
                      <AppSidebar.Item href="/checkout" active>
                        Overview
                      </AppSidebar.Item>
                      <AppSidebar.Item href="/keys">Keys</AppSidebar.Item>
                    </AppSidebar.Section>
                  </AppSidebar.Content>
                </>
              )}
            />
          }
        >
          <PageHeader start={<AppFrame.MenuButton />} title="Overview" />
          <p>{address}</p>
        </AppFrame>
      </AppSidebar.Provider>
    </div>
  );
}

const nav = () => screen.getByRole("navigation", { name: "Console", hidden: true });
const panel = () => {
  const el = document.querySelector("[data-sidebar-panel]")!;
  return el.hasAttribute("data-panel-over") ? "over" : el.hasAttribute("data-panel-hidden") ? "hidden" : "beside";
};
const tile = () => within(nav()).getByRole("link", { name: "Project" });

/** How it came over the page, on which screen, from which page, and by what. */
const WAYS: [string, Screen, string, () => void][] = [
  [
    "by a finger on another area of a tablet",
    { width: 1180, height: 820, touch: true },
    "/home",
    () => (fireEvent.pointerDown(tile(), { pointerType: "touch" }), fireEvent.click(tile(), { detail: 1 })),
  ],
  ["with [ in a small window", { width: 700 }, "/checkout", () => fireEvent.keyDown(window, { key: "[" })],
];

async function open([, size, start, show]: (typeof WAYS)[number]) {
  localStorage.setItem("kaeso:console:collapsed", "true");
  screenOf(size);
  render(<Console start={start} />);
  await act(() => new Promise((resolve) => setTimeout(resolve, 5)));
  await act(() => lazyModulesSettled());
  expect(panel()).toBe("hidden");
  show();
  expect(panel()).toBe("over");
  commits = [];
  return userEvent.setup();
}

afterEach(() => {
  localStorage.clear();
  vi.restoreAllMocks();
});

describe.each(WAYS)("a panel that was brought over the page %s", (...way) => {
  it.each([
    ["a project from the list at its head", "Checkout assistant", "option", "Search ranking", "/search"],
    ["all projects", "Checkout assistant", "option", "All projects", "/projects"],
    ["an organization from the rail's menu", "Northwind Labs", "menuitem", "Globex", "/globex"],
  ] as const)("goes in the commit that brings the next page: %s", async (_what, opener, role, choice, next) => {
    const user = await open(way);
    await user.click(within(nav()).getByRole("button", { name: opener }));
    await user.click(await screen.findByRole(role, { name: choice }));
    // Until the page is there, the panel is what people look at.
    expect(panel()).toBe("over");
    await screen.findByText(next);
    expect(panel()).toBe("hidden");
    expect(commits).toEqual([`${next} hidden`]);
    // Nothing that can't be reached any more keeps the focus.
    await waitFor(() => expect(document.activeElement?.closest("[inert]")).toBeNull());
  });

  it("goes with a page of the panel", async () => {
    const user = await open(way);
    await user.click(within(nav()).getByRole("link", { name: "Keys" }));
    await screen.findByText("/keys");
    expect(commits).toEqual(["/keys hidden"]);
  });

  it.each([
    ["the page", async (user: ReturnType<typeof userEvent.setup>) => user.click(within(nav()).getByRole("link", { name: "Overview" }))],
    [
      "the project",
      async (user: ReturnType<typeof userEvent.setup>) => {
        await user.click(within(nav()).getByRole("button", { name: "Checkout assistant" }));
        await user.click(await screen.findByRole("option", { name: "Checkout assistant" }));
      },
    ],
  ])("goes at once with %s people are on, and with it where they come from elsewhere", async (_what, choose) => {
    const user = await open(way);
    await choose(user);
    await waitFor(() => expect(panel()).toBe("hidden"));
    expect(screen.getByRole("main")).toHaveTextContent("/checkout");
    expect(commits).toEqual(way[2] === "/checkout" ? [] : ["/checkout hidden"]);
  });

  it("gives the focus to the area's tile when a project is chosen by keyboard", async () => {
    const user = await open(way);
    within(nav()).getByRole("button", { name: "Checkout assistant" }).focus();
    await user.keyboard("{Enter}");
    await screen.findByRole("option", { name: "Search ranking" });
    await user.keyboard("{ArrowDown}{Enter}");
    await screen.findByText("/search");
    expect(panel()).toBe("hidden");
    await waitFor(() => expect(tile()).toHaveFocus());
  });

  it("stays when the list or a menu closes alone, and with a choice that leads nowhere", async () => {
    const user = await open(way);
    const name = within(nav()).getByRole("button", { name: "Checkout assistant" });
    await user.click(name);
    await screen.findByRole("option", { name: "Search ranking" });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("option")).toBeNull());
    expect(panel()).toBe("over");
    await user.click(name);
    await screen.findByRole("option", { name: "Search ranking" });
    await user.click(screen.getByRole("main", { hidden: true }));
    await waitFor(() => expect(screen.queryByRole("option")).toBeNull());
    await act(() => new Promise((resolve) => setTimeout(resolve, 250)));
    expect(panel()).toBe("over");
    await user.click(within(nav()).getByRole("button", { name: "Northwind Labs" }));
    await user.click(await screen.findByRole("menuitem", { name: "Copy link" }));
    await act(() => new Promise((resolve) => setTimeout(resolve, 250)));
    expect(panel()).toBe("over");
    // The next Escape is the panel's own.
    await user.keyboard("{Escape}");
    expect(panel()).toBe("hidden");
  });
});

it("a panel beside the page never goes, whatever is chosen", async () => {
  screenOf({ width: 1440 });
  render(<Console />);
  await act(() => new Promise((resolve) => setTimeout(resolve, 5)));
  await act(() => lazyModulesSettled());
  const user = userEvent.setup();
  await user.click(within(nav()).getByRole("button", { name: "Checkout assistant" }));
  await user.click(await screen.findByRole("option", { name: "Checkout assistant" }));
  await user.click(within(nav()).getByRole("button", { name: "Checkout assistant" }));
  await user.click(await screen.findByRole("option", { name: "Search ranking" }));
  await screen.findByText("/search");
  expect(panel()).toBe("beside");
  await user.click(within(nav()).getByRole("link", { name: "Keys" }));
  await screen.findByText("/keys");
  expect(panel()).toBe("beside");
});
