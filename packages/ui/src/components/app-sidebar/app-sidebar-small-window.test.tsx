import { afterEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { screenOf } from "../../../test/phone.js";
import type { Screen } from "../../../test/screen.js";
import { icons } from "../../icons/vocabulary.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import { AppFrame, PEEK_DELAY } from "../app-frame/app-frame.js";
import { PageHeader } from "../page-header/page-header.js";
import { AppSidebar } from "./app-sidebar.js";

// The part that listens to the page loads once the page is idle.
vi.mock("../../utils/when-idle.js", () => ({
  whenIdle: (run: () => void) => {
    const timer = setTimeout(run);
    return () => clearTimeout(timer);
  },
}));
await import("../tooltip/tooltip-root.js");
await import("./app-sidebar-feel.js");

const STORED = "kaeso:console:collapsed";

function Console({ onPress, page = "#overview", address = "/", resizable }: { onPress?: () => void; page?: string; address?: string; resizable?: boolean }) {
  return (
    <AppSidebar.Provider storageKey="console" hideBelow={1080}>
      <AppFrame
        sidebar={
          <AppSidebar
            aria-label="Console"
            area="home"
            page={address}
            resizable={resizable}
            rail={
              <AppSidebar.Rail>
                <AppSidebar.RailItem icon={icons.home} label="Home" href="#home" area="home" />
                <AppSidebar.RailItem icon={icons.settings} label="Settings" href="#settings" area="settings" />
              </AppSidebar.Rail>
            }
            panel={(area) => (
              <>
                <AppSidebar.Title action={<AppSidebar.CollapseToggle />}>{area === "home" ? "Northwind Labs" : "Its settings"}</AppSidebar.Title>
                <AppSidebar.Content>
                  <AppSidebar.Section>
                    <AppSidebar.Item href="#overview" active={page === "#overview"}>
                      Overview
                    </AppSidebar.Item>
                    <AppSidebar.Item href="#keys" active={page === "#keys"}>
                      Keys
                    </AppSidebar.Item>
                  </AppSidebar.Section>
                </AppSidebar.Content>
              </>
            )}
          />
        }
      >
        <PageHeader start={<AppFrame.MenuButton />} title="Overview" place="Northwind Labs" />
        <input aria-label="Name" />
        <button type="button" onClick={onPress}>
          Save
        </button>
      </AppFrame>
    </AppSidebar.Provider>
  );
}

const frame = () => document.querySelector("[data-app-frame]")!;
const column = () => document.querySelector("[data-sidebar-panel]");
/** Where the panel is: beside the page, over it, or out of sight. */
const panel = () =>
  !column() ? "none" : column()!.hasAttribute("data-panel-over") ? "over" : column()!.hasAttribute("data-panel-hidden") ? "hidden" : "beside";
const area = (name: string) => within(screen.getByRole("navigation", { name: "Console" })).getByRole("link", { name });

async function open(size: Screen, onPress?: () => void) {
  const resize = screenOf(size);
  render(<Console {...(onPress ? { onPress } : {})} />);
  await act(() => new Promise((resolve) => setTimeout(resolve, 5)));
  await act(() => lazyModulesSettled());
  return resize;
}

/** A finger's press: where it lands, then the click the browser makes of it, which names its pointer in its own way. */
function tap(el: Element, pointerType: string | undefined = "touch") {
  fireEvent.pointerDown(el, { pointerType: "touch" });
  const click = new MouseEvent("click", { bubbles: true, cancelable: true, detail: 1 });
  if (pointerType) Object.defineProperty(click, "pointerType", { value: pointerType });
  fireEvent(el, click);
}

afterEach(() => {
  localStorage.clear();
  vi.restoreAllMocks();
});

describe("a frame whose sidebar has a rail", () => {
  it.each<[string, Screen, "sidebar" | "phone", string]>([
    ["1440px", { width: 1440 }, "sidebar", "beside"],
    ["1080px, where the panel docks by itself", { width: 1080 }, "sidebar", "beside"],
    ["1079px", { width: 1079 }, "sidebar", "hidden"],
    ["960px", { width: 960 }, "sidebar", "hidden"],
    ["640px", { width: 640 }, "sidebar", "hidden"],
    ["639px with a mouse", { width: 639 }, "sidebar", "hidden"],
    ["400px with a mouse", { width: 400, height: 300 }, "sidebar", "hidden"],
    ["a tablet held upright", { width: 820, height: 1180, touch: true }, "sidebar", "hidden"],
    ["640px with a finger", { width: 640, touch: true }, "sidebar", "hidden"],
    ["a low screen of 480px with a finger", { width: 900, height: 480, touch: true }, "sidebar", "hidden"],
    ["639px with a finger", { width: 639, touch: true }, "phone", "none"],
    ["a phone held sideways, 479px high", { width: 932, height: 479, touch: true }, "phone", "none"],
  ])("keeps it beside the page everywhere but on a phone: %s", async (_name, size, nav, shown) => {
    await open(size);
    expect(frame()).toHaveAttribute("data-frame-nav", nav);
    expect(panel()).toBe(shown);
    // The wide header has no second line for the place, which the sidebar names.
    expect(within(screen.getByRole("main")).queryAllByText("Northwind Labs")).toHaveLength(nav === "phone" ? 1 : 0);
  });

  it.each<[string, Screen]>([
    ["a small window", { width: 700 }],
    ["a phone", { width: 390, height: 844, touch: true }],
  ])("keeps the panel of a picture of it on %s", (_name, size) => {
    screenOf(size);
    render(
      <AppSidebar.Provider hideBelow={0}>
        <AppSidebar
          aria-label="Console"
          area="home"
          rail={<AppSidebar.Rail />}
          panel={() => (
            <ul>
              <AppSidebar.Item href="#overview">Overview</AppSidebar.Item>
            </ul>
          )}
        />
      </AppSidebar.Provider>,
    );
    expect(panel()).toBe("beside");
    expect(screen.getByRole("link", { name: "Overview" })).toBeInTheDocument();
  });

  it("says nothing of it where the sidebar has no rail", () => {
    render(<AppFrame sidebar={<nav />}>Page</AppFrame>);
    expect(frame()).not.toHaveAttribute("data-frame-nav");
  });
});

describe("the panel of a small window", () => {
  it.each([true, false])("follows what the person chose from 960px on, and under it is never beside the page (chosen: hidden %s)", async (hidden) => {
    localStorage.setItem(STORED, String(hidden));
    const resize = await open({ width: 960 });
    expect(panel()).toBe(hidden ? "hidden" : "beside");
    resize({ width: 959 });
    expect(panel()).toBe("hidden");
    resize({ width: 960 });
    expect(panel()).toBe(hidden ? "hidden" : "beside");
    expect(localStorage.getItem(STORED)).toBe(String(hidden));
  });

  it("comes over the page with [ and the page's button, goes with Escape and gives the focus back, and is no choice for wider windows", async () => {
    const user = userEvent.setup();
    const resize = await open({ width: 700 });
    fireEvent.keyDown(window, { key: "[" });
    expect(panel()).toBe("over");
    fireEvent.keyDown(window, { key: "[" });
    expect(panel()).toBe("hidden");

    const button = screen.getByRole("button", { name: "Expand sidebar" });
    await user.click(button);
    expect(panel()).toBe("over");
    const collapse = screen.getByRole("button", { name: "Collapse sidebar" });
    expect(collapse).toHaveAttribute("aria-expanded", "true");
    await waitFor(() => expect(collapse).toHaveFocus());
    fireEvent.keyDown(collapse, { key: "Escape" });
    expect(panel()).toBe("hidden");
    await waitFor(() => expect(button).toHaveFocus());

    fireEvent.click(button);
    fireEvent.click(collapse);
    expect(panel()).toBe("hidden");
    expect(localStorage.getItem(STORED)).toBeNull();
    // Opened over the page and made wide, the window has the panel as the person left it there.
    fireEvent.keyDown(window, { key: "[" });
    resize({ width: 1440 });
    expect(panel()).toBe("beside");
    resize({ width: 700 });
    expect(panel()).toBe("hidden");
  });

  it("stays when the pointer leaves it, and goes with a press beside it or a chosen page", async () => {
    const saved = vi.fn();
    await open({ width: 700 }, saved);
    fireEvent.keyDown(window, { key: "[" });
    fireEvent.pointerLeave(screen.getByRole("navigation", { name: "Console" }), { pointerType: "mouse" });
    await act(() => new Promise((resolve) => setTimeout(resolve, 400)));
    expect(panel()).toBe("over");
    // A mouse's press goes where it points; there is no dimmed page to press first.
    fireEvent.pointerDown(screen.getByRole("button", { name: "Save" }), { pointerType: "mouse" });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(panel()).toBe("hidden");
    expect(saved).toHaveBeenCalledOnce();

    fireEvent.keyDown(window, { key: "[" });
    fireEvent.click(within(screen.getByRole("navigation", { name: "Console" })).getByRole("link", { name: "Overview" }), { detail: 1 });
    await waitFor(() => expect(panel()).toBe("hidden"));
  });

  it("stays when the pointer goes from the page's button to what opened over it, as Search does", async () => {
    await open({ width: 700 });
    const button = screen.getByRole("button", { name: "Expand sidebar" });
    await userEvent.click(button);
    expect(panel()).toBe("over");
    // Whatever comes over the button takes the pointer from it: the panel itself, or Search a moment later.
    fireEvent.pointerLeave(button, { pointerType: "mouse" });
    await act(() => new Promise((resolve) => setTimeout(resolve, 300)));
    expect(panel()).toBe("over");
  });

  it("stays when it is asked for while the pointer that rested on the page's button is on its way out", async () => {
    await open({ width: 700 });
    const button = screen.getByRole("button", { name: "Expand sidebar" });
    fireEvent.pointerEnter(button, { pointerType: "mouse", clientX: 80, clientY: 24 });
    await waitFor(() => expect(panel()).toBe("over"), { timeout: PEEK_DELAY * 2 });
    fireEvent.pointerLeave(button, { pointerType: "mouse" });
    fireEvent.keyDown(window, { key: "[" });
    await act(() => new Promise((resolve) => setTimeout(resolve, 300)));
    expect(panel()).toBe("over");
  });

  it("goes by the same rules where its width is fixed", async () => {
    screenOf({ width: 700 });
    render(<Console resizable={false} />);
    await act(() => new Promise((resolve) => setTimeout(resolve, 5)));
    await act(() => lazyModulesSettled());
    fireEvent.keyDown(window, { key: "[" });
    expect(panel()).toBe("over");
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(panel()).toBe("hidden");
    fireEvent.keyDown(window, { key: "[" });
    fireEvent.pointerDown(screen.getByRole("button", { name: "Save" }), { pointerType: "mouse" });
    expect(panel()).toBe("hidden");
  });

  it("leaves a key and a press to a dialog that lies over it, one layer at a time", async () => {
    await open({ width: 700 });
    fireEvent.keyDown(window, { key: "[" });
    const ground = document.createElement("div");
    ground.setAttribute("data-backdrop", "");
    document.body.append(ground);
    fireEvent.keyDown(ground, { key: "Escape" });
    fireEvent.pointerDown(ground, { pointerType: "mouse" });
    fireEvent.keyDown(ground, { key: "[" });
    expect(panel()).toBe("over");
    ground.remove();
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(panel()).toBe("hidden");
  });

  it("goes with the page when the next one is chosen elsewhere, as in the palette", async () => {
    screenOf({ width: 700 });
    const { rerender } = render(<Console page="#overview" />);
    await act(() => new Promise((resolve) => setTimeout(resolve, 5)));
    await act(() => lazyModulesSettled());
    fireEvent.keyDown(window, { key: "[" });
    rerender(<Console page="#overview" />);
    expect(panel()).toBe("over");
    rerender(<Console page="#keys" address="/keys" />);
    await waitFor(() => expect(panel()).toBe("hidden"));
  });

  it("answers a press on the area people are in, and shows another area's pages in the panel that is open", async () => {
    await open({ width: 700 });
    fireEvent.click(area("Home"));
    expect(panel()).toBe("over");
    fireEvent.click(area("Home"));
    expect(panel()).toBe("hidden");
    expect(localStorage.getItem(STORED)).toBeNull();
  });

  it("opens an area with a finger's first press and goes there with the next; a press beside it only puts it away", async () => {
    const saved = vi.fn();
    await open({ width: 820, height: 1180, touch: true }, saved);
    const went = vi.fn((e: Event) => void e.preventDefault());
    tap(area("Settings"));
    expect(panel()).toBe("over");
    expect(screen.getByText("Its settings")).toBeInTheDocument();
    tap(screen.getByRole("button", { name: "Save" }));
    expect(panel()).toBe("hidden");
    expect(saved).not.toHaveBeenCalled();
    tap(screen.getByRole("button", { name: "Save" }));
    expect(saved).toHaveBeenCalledOnce();

    tap(area("Settings"));
    area("Settings").addEventListener("click", (e) => (went(e), undefined));
    let followed = true;
    area("Settings").parentElement!.addEventListener("click", (e) => (followed = !e.defaultPrevented), { capture: true });
    tap(area("Settings"));
    expect(followed).toBe(true);
    expect(went).toHaveBeenCalledOnce();
    expect(panel()).toBe("hidden");
  });

  it.each([
    ["a finger's, as Chromium does", "touch"],
    ["a mouse's, as WebKit does", "mouse"],
    ["nobody's, as a plain mouse event does", undefined],
  ])("opens an area with a finger's first press where the browser calls its click %s", async (_name, pointerType) => {
    await open({ width: 820, height: 1180, touch: true });
    let left = false;
    document.addEventListener("click", (e) => (left = !e.defaultPrevented), { once: true });
    tap(area("Settings"), pointerType);
    expect(panel()).toBe("over");
    expect(left).toBe(false);
  });

  it("takes no key, script or mouse for a finger that pressed before", async () => {
    await open({ width: 820, height: 1180, touch: true });
    const settings = area("Settings");
    const follows = () => {
      let followed = false;
      document.addEventListener("click", (e) => ((followed = !e.defaultPrevented), e.preventDefault()), { once: true });
      return () => followed;
    };
    // After a tap that opened the panel and was put away again.
    tap(settings);
    fireEvent.keyDown(document.body, { key: "Escape" });
    let followed = follows();
    fireEvent.click(settings, { detail: 0 });
    expect(followed()).toBe(true);
    expect(panel()).toBe("hidden");
    // After a press that became no click, as when it scrolls the rail.
    fireEvent.pointerDown(settings, { pointerType: "touch" });
    followed = follows();
    fireEvent.click(settings, { detail: 0 });
    expect(followed()).toBe(true);
    // A mouse beside the touch screen.
    fireEvent.pointerDown(settings, { pointerType: "touch" });
    fireEvent.pointerDown(settings, { pointerType: "mouse" });
    followed = follows();
    fireEvent.click(settings, { detail: 1 });
    expect(followed()).toBe(true);
    expect(panel()).toBe("hidden");
  });

  it("answers a finger only with what it pressed once it has waited, so a drag swallows no later press", async () => {
    const saved = vi.fn();
    await open({ width: 820, height: 1180, touch: true }, saved);
    tap(area("Home"));
    vi.useFakeTimers();
    try {
      fireEvent.pointerDown(screen.getByRole("main"), { pointerType: "touch" });
      act(() => vi.advanceTimersByTime(600));
    } finally {
      vi.useRealTimers();
    }
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(saved).toHaveBeenCalledOnce();
  });

  it("answers the button installed desktop apps press, which a small window no longer shows", async () => {
    await open({ width: 700 });
    const theirs = document.querySelector<HTMLElement>('[data-phone-bar] button[aria-haspopup="dialog"]')!;
    expect(document.querySelector("[data-phone-bar]")).toHaveClass("hidden");
    fireEvent.click(theirs);
    expect(panel()).toBe("over");
    fireEvent.click(theirs);
    expect(panel()).toBe("hidden");
    // Newer ones press the panel's own button, also while the panel is out of sight.
    const own = document.querySelector<HTMLElement>("[data-sidebar-root] [data-sidebar-collapse]")!;
    fireEvent.click(own);
    expect(panel()).toBe("over");
    fireEvent.click(own);
    expect(panel()).toBe("hidden");
  });

  it("docks for them where the page has the room, as the person's choice", async () => {
    await open({ width: 1000 });
    fireEvent.click(document.querySelector('[data-phone-bar] button[aria-haspopup="dialog"]')!);
    expect(panel()).toBe("beside");
    expect(localStorage.getItem(STORED)).toBe("false");
  });

  it("keeps a form's content and the page's own nodes while the window is dragged to 480px and back", async () => {
    const resize = await open({ width: 1440 });
    const name = screen.getByRole("textbox", { name: "Name" });
    fireEvent.change(name, { target: { value: "checkout-web" } });
    const seen: string[] = [];
    for (const width of [1100, 1079, 1000, 959, 700, 639, 480, 639, 700, 960, 1079, 1080, 1440]) {
      resize({ width });
      if (seen.at(-1) !== panel()) seen.push(panel());
    }
    expect(seen).toEqual(["beside", "hidden", "beside"]);
    expect(screen.getByRole("textbox", { name: "Name" })).toBe(name);
    expect(name).toHaveValue("checkout-web");
  });

  it("closes a phone's menu when the screen is one no more", async () => {
    const resize = await open({ width: 390, height: 844, touch: true });
    fireEvent.click(within(screen.getByRole("main")).getByRole("button", { name: "Open navigation" }));
    await screen.findByRole("dialog", { name: "Navigation" });
    resize({ width: 820, height: 1180, touch: true });
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Navigation" })).toBeNull());
    expect(panel()).toBe("hidden");
    resize({ width: 390, height: 844, touch: true });
    expect(screen.queryByRole("dialog", { name: "Navigation" })).toBeNull();
  });
});
