import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { LinkProvider, type LinkComponentProps } from "../../utils/link-provider.js";
import { SidebarSheetContext } from "../sidebar/sidebar-context.js";
import { PhoneNavPending } from "../phone-nav-pending/phone-nav-pending.js";
import { SiteNav, type SiteNavFamily, type SiteNavPage, type SiteNavProps } from "./site-nav.js";

beforeEach(() => sessionStorage.clear());
afterEach(() => vi.restoreAllMocks());

const page = (title: string, more: Partial<SiteNavPage> = {}): SiteNavPage => ({ id: title, title, href: `/${title.toLowerCase()}`, ...more });
const families: SiteNavFamily[] = [
  { id: "start", pages: [page("Overview"), page("Changelog", { external: true, trailing: "107" })] },
  { id: "fields", title: "Fields", pages: [page("ModelSelect"), page("Select", { words: ["drop down", "picker"] }), page("Textarea")] },
  {
    id: "layers",
    title: "Layers",
    pages: [page("Dialog", { words: ["modal"] }), page("Sheet", { depth: 1 }), page("Menü", { tucked: true, words: ["dropdown"] })],
  },
];

const Anchor = ({ href, onClick, children, ...props }: LinkComponentProps) => (
  <a
    href={href}
    {...props}
    onClick={(e) => {
      e.preventDefault();
      onClick?.(e);
      window.dispatchEvent(new CustomEvent("went", { detail: href }));
    }}
  >
    {children}
  </a>
);

function Site({ open = true, close = () => undefined, ...props }: Partial<SiteNavProps> & { open?: boolean; close?: () => void }) {
  return (
    <LinkProvider component={Anchor}>
      <SidebarSheetContext.Provider value={{ close, peek: false, open }}>
        <SiteNav aria-label="Documentation" search="Find a page" families={families} current="Select" {...props} />
      </SidebarSheetContext.Provider>
    </LinkProvider>
  );
}

const family = (name: string) => screen.getByRole("button", { name });
const names = () => screen.getAllByRole("link").map((a) => a.querySelector("[data-name]")?.textContent);
const field = () => screen.getByRole("searchbox", { name: "Find a page" });

describe("SiteNav", () => {
  it("shows the few pages first and the family of the current page open, which it marks", async () => {
    render(<Site />);
    expect(names()).toEqual(["Overview", "Changelog", "ModelSelect", "Select", "Textarea"]);
    expect(screen.getByRole("link", { current: "page" })).toHaveTextContent("Select");
    expect(family("Fields")).toHaveAttribute("aria-expanded", "true");
    expect(family("Layers")).toHaveAttribute("aria-expanded", "false");
    await userEvent.click(family("Layers"));
    expect(within(screen.getByRole("group", { name: "Layers" })).getAllByRole("link")).toHaveLength(2);
    await userEvent.click(family("Fields"));
    expect(names()).toEqual(["Overview", "Changelog", "Dialog", "Sheet"]);
  });

  it("leads to another site in a new tab", () => {
    render(<Site />);
    const link = screen.getByRole("link", { name: /Changelog/ });
    expect(link).toHaveAttribute("target", "_blank");
    expect(link).toHaveTextContent("107");
  });

  it("finds pages by their name and by other words for them, the best first, and nothing at all in one line", async () => {
    render(<Site />);
    await userEvent.type(field(), "select");
    expect(names()).toEqual(["Select", "ModelSelect"]);
    expect(screen.queryByRole("button", { name: "Fields" })).toBeNull();
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("2 results"));
    await userEvent.clear(field());
    // A page tucked away under another is found, too, without its accents and wherever another word for it begins.
    await userEvent.type(field(), "menu");
    expect(names()).toEqual(["Menü"]);
    await userEvent.clear(field());
    await userEvent.type(field(), "down");
    expect(names()).toEqual(["Select"]);
    await userEvent.clear(field());
    await userEvent.type(field(), "drop-down");
    expect(names()).toEqual(["Select", "Menü"]);
    await userEvent.type(field(), "qq");
    expect(screen.queryAllByRole("link")).toHaveLength(0);
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("No page by that name"));
  });

  it("opens the first page found with Enter, and nothing while nothing is asked for", async () => {
    const went = vi.fn();
    window.addEventListener("went", (e) => went((e as CustomEvent).detail));
    render(<Site />);
    await userEvent.type(field(), "{Enter}");
    expect(went).not.toHaveBeenCalled();
    await userEvent.type(field(), "sheet{Enter}");
    expect(went).toHaveBeenCalledExactlyOnceWith("/sheet");
  });

  it("empties the field with Escape and with its button, and when the menu closes", async () => {
    const { rerender } = render(<Site />);
    await userEvent.type(field(), "sheet{Escape}");
    expect(field()).toHaveValue("");
    expect(family("Fields")).toBeInTheDocument();
    await userEvent.type(field(), "sheet");
    await userEvent.click(screen.getByRole("button", { name: "Clear search" }));
    expect(field()).toHaveValue("");
    await userEvent.type(field(), "sheet");
    rerender(<Site open={false} />);
    expect(field()).toHaveValue("");
  });

  it("closes with its cross, and leads home with the wordmark", async () => {
    const close = vi.fn();
    render(<Site close={close} brandHref="/" brandLabel="Kaeso UI home" foot={<p>English</p>} />);
    await userEvent.click(screen.getByRole("button", { name: "Close navigation" }));
    expect(close).toHaveBeenCalledOnce();
    expect(screen.getByRole("link", { name: "Kaeso UI home" })).toHaveAttribute("href", "/");
    expect(screen.getByText("English")).toBeInTheDocument();
  });

  it("leaves the families as they are when a page is chosen in it, and shows the page's own alone after another way to it", async () => {
    const { rerender } = render(<Site />);
    const go = (to: string) => rerender(<Site current={to} />);
    await userEvent.click(family("Layers"));
    await userEvent.click(screen.getByRole("link", { name: "Dialog" }));
    go("Dialog");
    expect(family("Fields")).toHaveAttribute("aria-expanded", "true");
    expect(family("Layers")).toHaveAttribute("aria-expanded", "true");
    go("Textarea");
    expect(family("Fields")).toHaveAttribute("aria-expanded", "true");
    expect(family("Layers")).toHaveAttribute("aria-expanded", "false");
    go("Overview");
    expect(family("Fields")).toHaveAttribute("aria-expanded", "false");
  });

  it("remembers under its name what was open and how far it was scrolled, for the same page", async () => {
    const first = render(<Site storageKey="docs" />);
    await userEvent.click(family("Layers"));
    const list = document.querySelector("[data-site-nav-list]")!;
    Object.defineProperty(list, "clientHeight", { value: 300 });
    act(() => {
      list.scrollTop = 120;
      list.dispatchEvent(new Event("scroll"));
    });
    first.unmount();
    const second = render(<Site storageKey="docs" />);
    expect(family("Layers")).toHaveAttribute("aria-expanded", "true");
    expect(document.querySelector("[data-site-nav-list]")!.scrollTop).toBe(120);
    second.unmount();
    render(<Site storageKey="docs" current="Overview" />);
    expect(family("Layers")).toHaveAttribute("aria-expanded", "false");
  });

  it("starts anew where what it kept can't be read", () => {
    sessionStorage.setItem("kaeso:docs:menu", "{");
    render(<Site storageKey="docs" />);
    expect(family("Fields")).toHaveAttribute("aria-expanded", "true");
  });

  it("stands in as many columns as show every name whole, by its own width and not the window's", () => {
    const room = { list: 700, name: 60 };
    const { clientWidth } = Object.getOwnPropertyDescriptors(HTMLElement.prototype);
    // A name's column is as wide as its list has columns for.
    Object.defineProperty(HTMLElement.prototype, "clientWidth", {
      configurable: true,
      get(this: HTMLElement) {
        const list = this.closest("ul");
        if (!list || list === this) return room.list;
        return room.list / (list.hasAttribute("data-four") ? 4 : list.hasAttribute("data-one") ? 1 : 2) - 16;
      },
    });
    vi.spyOn(Element.prototype, "scrollWidth", "get").mockImplementation(function (this: Element) {
      return this.textContent === "ModelSelect" ? 200 : room.name;
    });
    const columns = (name: string) =>
      screen
        .getByRole("link", { name })
        .closest("ul")!
        .getAttributeNames()
        .filter((attribute) => attribute.startsWith("data-"));
    const wide = render(<Site />);
    expect(columns("Overview")).toEqual(["data-four"]);
    expect(columns("ModelSelect")).toEqual(["data-two"]);
    wide.unmount();
    room.list = 300;
    render(<Site />);
    expect(columns("Overview")).toEqual(["data-two"]);
    expect(columns("ModelSelect")).toEqual(["data-one"]);
    if (clientWidth) Object.defineProperty(HTMLElement.prototype, "clientWidth", clientWidth);
    else Reflect.deleteProperty(HTMLElement.prototype, "clientWidth");
  });

  it("makes way for a page that another way than its rows leads to", () => {
    const close = vi.fn();
    const { rerender } = render(<Site close={close} />);
    rerender(<Site close={close} current="Select" brandLabel="Kaeso" />);
    expect(close).not.toHaveBeenCalled();
    rerender(<Site close={close} current="Dialog" />);
    expect(close).toHaveBeenCalledOnce();
    rerender(<Site close={close} open={false} current="Sheet" />);
    expect(close).toHaveBeenCalledOnce();
  });

  it("leaves Enter and Escape to an input method that is writing a word", () => {
    const went = vi.fn();
    window.addEventListener("went", went);
    render(<Site />);
    fireEvent.change(field(), { target: { value: "sheet" } });
    fireEvent.keyDown(field(), { key: "Enter", isComposing: true });
    fireEvent.keyDown(field(), { key: "Enter", keyCode: 229 });
    fireEvent.keyDown(field(), { key: "Escape", isComposing: true });
    expect(went).not.toHaveBeenCalled();
    expect(field()).toHaveValue("sheet");
    fireEvent.keyDown(field(), { key: "Enter" });
    expect(went).toHaveBeenCalledOnce();
  });

  it("has its own line on top while it loads", async () => {
    const close = vi.fn();
    render(
      <SidebarSheetContext.Provider value={{ close, peek: false, open: true }}>
        <PhoneNavPending aria-label="Documentation" brandHref="/" brandLabel="Kaeso UI home" />
      </SidebarSheetContext.Provider>,
    );
    expect(screen.getByRole("link", { name: "Kaeso UI home" })).toHaveAttribute("href", "/");
    await userEvent.click(screen.getByRole("button", { name: "Close navigation" }));
    expect(close).toHaveBeenCalledOnce();
  });

  it("lets titles take a second line in one column", () => {
    render(<Site pages="titles" />);
    expect(screen.getByRole("link", { name: "Select" }).closest("ul")).toHaveClass("flex-col");
  });
});
