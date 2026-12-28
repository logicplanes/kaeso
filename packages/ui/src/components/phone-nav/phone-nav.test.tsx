import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { icons } from "../../icons/vocabulary.js";
import { SidebarSheetContext } from "../sidebar/sidebar-context.js";
import { PhoneNavPending } from "../phone-nav-pending/phone-nav-pending.js";
import { PhoneNav } from "./phone-nav.js";

afterEach(() => vi.restoreAllMocks());

const nav = () => screen.getByRole("navigation", { name: "Console" });

describe("PhoneNav", () => {
  it("closes its sheet with the button beside the place, and says what pressing the place does", async () => {
    const close = vi.fn();
    const others = vi.fn();
    render(
      <SidebarSheetContext.Provider value={{ close, peek: false, open: true }}>
        <PhoneNav
          aria-label="Console"
          place={
            <PhoneNav.Place avatar={<i />} description="Switch project" onClick={others}>
              Checkout assistant
            </PhoneNav.Place>
          }
        >
          <PhoneNav.Note>Nothing here</PhoneNav.Note>
        </PhoneNav>
      </SidebarSheetContext.Provider>,
    );
    await userEvent.click(within(nav()).getByRole("button", { name: "Close navigation" }));
    expect(close).toHaveBeenCalledOnce();
    const place = within(nav()).getByRole("button", { name: "Checkout assistant" });
    expect(place).toHaveAttribute("aria-expanded", "false");
    expect(place).toHaveAccessibleDescription("Switch project");
    await userEvent.click(place);
    expect(others).toHaveBeenCalledOnce();
    expect(within(nav()).getByText("Nothing here")).toBeInTheDocument();
  });

  it("names a place there is no way from without making it a button", () => {
    render(
      <PhoneNav aria-label="Console" place={<PhoneNav.Place avatar={<i />}>Northwind Labs</PhoneNav.Place>}>
        {null}
      </PhoneNav>,
    );
    expect(screen.getByText("Northwind Labs")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Northwind Labs" })).toBeNull();
  });

  it("heads a group, marks the page one is on and says what needs the person", () => {
    render(
      <PhoneNav aria-label="Console" place={null}>
        <PhoneNav.Group label="Gateway" shape="tiles">
          <PhoneNav.Item icon={icons.key} href="/keys" active>
            API keys
          </PhoneNav.Item>
          <PhoneNav.Item icon={icons.limit} href="/limits" mark="a budget is over 90% used">
            Limits
          </PhoneNav.Item>
          <PhoneNav.Item icon={icons.help} href="https://docs.example.com" external>
            Documentation
          </PhoneNav.Item>
        </PhoneNav.Group>
      </PhoneNav>,
    );
    const group = within(screen.getByRole("group", { name: "Gateway" }));
    expect(group.getByRole("link", { name: "API keys" })).toHaveAttribute("aria-current", "page");
    expect(group.getByRole("link", { name: "Limits: a budget is over 90% used" })).not.toHaveAttribute("aria-current");
    expect(group.getByRole("link", { name: /^Documentation/ })).toHaveAttribute("target", "_blank");
  });

  it("hands a plain press of a link to the app, and one with a key to the browser", async () => {
    const chosen = vi.fn();
    const followed: boolean[] = [];
    render(
      <div onClick={(e) => (followed.push(!e.defaultPrevented), e.preventDefault())}>
        <PhoneNav aria-label="Console" place={null}>
          <PhoneNav.Group>
            <PhoneNav.Item href="/triage" onSelect={chosen}>
              Support triage
            </PhoneNav.Item>
          </PhoneNav.Group>
        </PhoneNav>
      </div>,
    );
    const user = userEvent.setup();
    const link = screen.getByRole("link", { name: "Support triage" });
    await user.click(link);
    expect(chosen).toHaveBeenCalledOnce();
    await user.keyboard("{Meta>}");
    await user.click(link);
    expect(chosen).toHaveBeenCalledOnce();
    expect(followed).toEqual([false, true]);
  });

  it("empties its field with the button or Escape, which closes nothing while something is typed", async () => {
    const submitted = vi.fn();
    const escaped = vi.fn();
    function Field() {
      const [query, setQuery] = useState("");
      return <PhoneNav.Search label="Search" value={query} onValueChange={setQuery} onSubmit={submitted} />;
    }
    render(
      <div onKeyDown={(e) => e.key === "Escape" && escaped()}>
        <Field />
      </div>,
    );
    const user = userEvent.setup();
    const field = screen.getByRole("searchbox", { name: "Search" });
    await user.type(field, "keys{Enter}");
    expect(submitted).toHaveBeenCalledOnce();
    await user.keyboard("{Escape}");
    expect(field).toHaveValue("");
    expect(escaped).not.toHaveBeenCalled();
    await user.keyboard("{Escape}");
    expect(escaped).toHaveBeenCalledOnce();
    await user.type(field, "logs");
    await user.click(screen.getByRole("button", { name: "Clear search" }));
    expect(field).toHaveValue("");
    expect(field, "the button is gone, and one goes on typing").toHaveFocus();
  });

  it("leaves Enter and Escape to an input method while it writes a word", () => {
    const submitted = vi.fn();
    const changed = vi.fn();
    render(<PhoneNav.Search label="Search" value="密钥" onValueChange={changed} onSubmit={submitted} />);
    const field = screen.getByRole("searchbox", { name: "Search" });
    for (const key of ["Enter", "Escape"]) {
      fireEvent.keyDown(field, { key, isComposing: true });
      fireEvent.keyDown(field, { key, keyCode: 229 });
    }
    expect(submitted).not.toHaveBeenCalled();
    expect(changed).not.toHaveBeenCalled();
  });

  it("puts what concerns a whole group on its heading's line, and names the group by the heading alone", async () => {
    const switched = vi.fn();
    render(
      <PhoneNav aria-label="Console" place={null}>
        <PhoneNav.Group label="Northwind Labs" action={<button onClick={switched}>Switch</button>}>
          <PhoneNav.Item href="/members">Members</PhoneNav.Item>
        </PhoneNav.Group>
      </PhoneNav>,
    );
    const group = within(screen.getByRole("group", { name: "Northwind Labs" }));
    await userEvent.click(group.getByRole("button", { name: "Switch" }));
    expect(switched).toHaveBeenCalledOnce();
    expect(group.getAllByRole("listitem")).toHaveLength(1);
  });

  it("drops the words under all the pictures as soon as one of them is cut, and keeps the names", () => {
    const wide = vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(40);
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(40);
    const areas = () => (
      <>
        <PhoneNav.Area icon={icons.home} label="Home" active />
        <PhoneNav.Area icon={icons.settings} label="Settings" mark="a new version is ready" />
      </>
    );
    const { rerender } = render(
      <PhoneNav aria-label="Console" place={null} areas={areas()}>
        {null}
      </PhoneNav>,
    );
    const row = document.querySelector("[data-phone-nav-areas]");
    expect(row).not.toHaveAttribute("data-pictures-only");
    wide.mockImplementation(function (this: HTMLElement) {
      return this.textContent === "Settings" ? 60 : 40;
    });
    rerender(
      <PhoneNav aria-label="Console" place={null} areas={areas()}>
        {null}
      </PhoneNav>,
    );
    expect(row).toHaveAttribute("data-pictures-only");
    expect(screen.getByRole("button", { name: "Home", pressed: true })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Settings: a new version is ready", pressed: false })).toBeInTheDocument();
  });

  it("starts another area at its top, and one that holds the page far down at that page", () => {
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(400);
    vi.spyOn(HTMLElement.prototype, "offsetTop", "get").mockImplementation(function (this: HTMLElement) {
      return this.getAttribute("aria-current") ? 900 : 0;
    });
    const app = (shows: string, active: boolean) => (
      <PhoneNav aria-label="Console" place={null} shows={shows}>
        <PhoneNav.Group>
          <PhoneNav.Item href="/a" active={active}>
            A
          </PhoneNav.Item>
        </PhoneNav.Group>
      </PhoneNav>
    );
    const { rerender } = render(app("settings", true));
    const list = document.querySelector("[data-phone-nav-list]")!;
    expect(list.scrollTop).toBe(700);
    rerender(app("home", false));
    expect(list.scrollTop).toBe(0);
  });

  it("says what was found once typing rests, in a region that is there before", () => {
    vi.useFakeTimers();
    const app = (said?: string) => (
      <PhoneNav aria-label="Console" place={null} said={said}>
        <PhoneNav.Note>Nothing matches</PhoneNav.Note>
      </PhoneNav>
    );
    const { rerender } = render(app());
    const region = screen.getByRole("status");
    expect(region).toBeEmptyDOMElement();
    rerender(app("12 results"));
    act(() => void vi.advanceTimersByTime(300));
    rerender(app("3 results"));
    act(() => void vi.advanceTimersByTime(300));
    expect(region).toBeEmptyDOMElement();
    act(() => void vi.advanceTimersByTime(300));
    expect(region).toHaveTextContent("3 results");
    vi.useRealTimers();
  });

  it("says that a link opens in a new tab, also where a picture or a mark names it", () => {
    render(
      <PhoneNav aria-label="Console" place={null} areas={<PhoneNav.Area icon={icons.help} label="Help" href="https://docs.example.com" />}>
        <PhoneNav.Group>
          <PhoneNav.Item icon={icons.help} href="https://docs.example.com/new" external mark="new pages">
            Guides
          </PhoneNav.Item>
        </PhoneNav.Group>
      </PhoneNav>,
    );
    expect(screen.getByRole("link", { name: "Help (opens in a new tab)" })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Guides: new pages (opens in a new tab)" })).toBeInTheDocument();
  });
});

describe("PhoneNavPending", () => {
  it("says it is busy only while it is open: built before, it waits for nothing yet", () => {
    render(
      <SidebarSheetContext.Provider value={{ close: vi.fn(), peek: false, open: false }}>
        <PhoneNavPending aria-label="Console" />
      </SidebarSheetContext.Provider>,
    );
    expect(document.querySelector("[aria-busy=true]")).toBeNull();
  });

  it("holds rows and can be closed while the menu loads, and says why there is none", async () => {
    const close = vi.fn();
    const app = (why?: string) => (
      <SidebarSheetContext.Provider value={{ close, peek: false, open: true }}>
        <PhoneNavPending aria-label="Console">{why}</PhoneNavPending>
      </SidebarSheetContext.Provider>
    );
    const { rerender } = render(app());
    expect(screen.getByRole("status", { name: "Loading navigation" })).toHaveAttribute("aria-busy", "true");
    await userEvent.click(within(nav()).getByRole("button", { name: "Close navigation" }));
    expect(close).toHaveBeenCalledOnce();
    rerender(app("The menu couldn't be loaded"));
    expect(screen.getByRole("alert")).toHaveTextContent("The menu couldn't be loaded");
    expect(screen.queryByRole("status")).toBeNull();
  });
});
