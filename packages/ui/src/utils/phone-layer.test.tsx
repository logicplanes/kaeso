import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { phone } from "../../test/phone.js";
import { AlertDialog, Dialog } from "../components/dialog/index.js";
import { Button } from "../components/button/index.js";
import { Menu } from "../components/menu/index.js";
import { Popover } from "../components/popover/index.js";
import { Select } from "../components/select/index.js";
import { Field } from "../components/field/index.js";
import { ThemeProvider } from "../theme/index.js";
import { Combobox } from "../components/combobox/index.js";
import { closeTopLayer, hasTopLayer } from "./phone-layer.js";

const layers = () => [...document.querySelectorAll<HTMLElement>("[data-phone-layer][data-open]")];
const handle = () => layers().at(-1)!.querySelector<HTMLElement>("[data-layer-handle]")!;

function drag(by: number) {
  const at = handle();
  const send = (kind: string, y: number, time: number) => {
    const e = new PointerEvent(kind, { clientX: 100, clientY: y, pointerId: 1, pointerType: "touch", isPrimary: true, button: 0, bubbles: true });
    Object.defineProperty(e, "timeStamp", { value: time });
    act(() => void at.dispatchEvent(e));
  };
  Object.defineProperty(layers().at(-1)!, "offsetHeight", { configurable: true, value: 400 });
  send("pointerdown", 300, 0);
  send("pointermove", 300 + by / 2, 400);
  send("pointermove", 300 + by, 800);
  send("pointerup", 300 + by, 1200);
}

const actions = (
  <Menu>
    <Menu.Trigger>
      <Button aria-label="More actions">…</Button>
    </Menu.Trigger>
    <Menu.Content>
      <Menu.Item>Export</Menu.Item>
    </Menu.Content>
  </Menu>
);

describe("a layer on a phone", () => {
  beforeEach(phone);
  afterEach(() => vi.restoreAllMocks());

  it("says what a menu is by the button that opened it, which it dims", async () => {
    render(actions);
    await userEvent.click(screen.getByRole("button", { name: "More actions" }));
    expect(within(await screen.findByRole("menu")).getByText("More actions")).toBeInTheDocument();
  });

  it("names a select by its label, its own or its field's", async () => {
    render(
      <>
        <Select aria-label="Time range" options={[{ value: "1h", label: "1 hour" }]} />
        <Field label="Role">
          <Select options={[{ value: "admin", label: "Admin" }]} />
        </Field>
      </>,
    );
    await userEvent.click(screen.getByRole("combobox", { name: "Time range" }));
    expect(handle()).toHaveTextContent("Time range");
    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(layers()).toHaveLength(0));
    await userEvent.click(screen.getByRole("combobox", { name: "Role" }));
    expect(handle()).toHaveTextContent("Role");
  });

  it("goes when it is dragged down by its head, gives the focus back, and stays after a short drag", async () => {
    render(actions);
    const trigger = screen.getByRole("button", { name: "More actions" });
    await userEvent.click(trigger);
    drag(20);
    await act(async () => void (await new Promise((done) => requestAnimationFrame(done))));
    expect(layers()).toHaveLength(1);
    drag(200);
    await waitFor(() => expect(layers()).toHaveLength(0));
    await waitFor(() => expect(trigger).toHaveFocus());
  });

  it("scrolls its rows without moving: only the head drags it", async () => {
    render(actions);
    await userEvent.click(screen.getByRole("button", { name: "More actions" }));
    const row = screen.getByRole("menuitem", { name: "Export" });
    fireEvent.pointerDown(row, { clientY: 300, pointerId: 1, pointerType: "touch", isPrimary: true });
    fireEvent.pointerMove(row, { clientY: 500, pointerId: 1, pointerType: "touch", isPrimary: true });
    expect(screen.getByRole("menu").style.transform).toBe("");
  });

  it("keeps the keyboard down when a popover opens over a search", async () => {
    render(
      <Popover>
        <Popover.Trigger>
          <Button>Filter</Button>
        </Popover.Trigger>
        <Popover.Content title="Add filter">
          <input aria-label="Find a filter" />
        </Popover.Content>
      </Popover>,
    );
    await userEvent.click(screen.getByRole("button", { name: "Filter" }));
    const popup = await screen.findByRole("dialog", { name: "Add filter" });
    await waitFor(() => expect(popup).toHaveFocus());
    expect(screen.getByRole("textbox", { name: "Find a filter" })).not.toHaveFocus();
  });

  it("asks before a drag loses what was entered, and comes back", async () => {
    const onOpenChange = vi.fn();
    render(
      <Dialog
        open
        onOpenChange={onOpenChange}
        title="Create key"
        unsaved={{ title: "Close without saving?", description: "What you entered is lost.", confirmLabel: "Close", cancelLabel: "Go back" }}
      />,
    );
    drag(300);
    expect(await screen.findByRole("alertdialog", { name: "Close without saving?" })).toBeInTheDocument();
    expect(onOpenChange).not.toHaveBeenCalled();
    await waitFor(() => expect(layers()[0]!.style.transform).toBe(""));
  });

  it("stands on the keyboard while it is open", async () => {
    const view = Object.assign(new EventTarget(), { height: 500, offsetTop: 0, scale: 1 });
    vi.stubGlobal("visualViewport", view);
    vi.stubGlobal("innerHeight", 844);
    const room = () => document.documentElement.style.getPropertyValue("--k-keyboard");
    const { rerender } = render(<AlertDialog open title="Delete key?" description="Apps using it stop." confirmLabel="Delete" onConfirm={() => {}} />);
    expect(room()).toBe("344px");
    view.height = 844;
    act(() => void view.dispatchEvent(new Event("resize")));
    expect(room()).toBe("0px");
    rerender(<AlertDialog open={false} title="Delete key?" description="Apps using it stop." confirmLabel="Delete" onConfirm={() => {}} />);
    await waitFor(() => expect(room()).toBe(""));
    vi.unstubAllGlobals();
  });

  it("doesn't take a pinch for a keyboard", async () => {
    const view = Object.assign(new EventTarget(), { height: 422, offsetTop: 0, scale: 2 });
    vi.stubGlobal("visualViewport", view);
    vi.stubGlobal("innerHeight", 844);
    render(<AlertDialog open title="Delete key?" description="Apps using it stop." confirmLabel="Delete" onConfirm={() => {}} />);
    expect(document.documentElement.style.getPropertyValue("--k-keyboard")).toBe("0px");
    vi.unstubAllGlobals();
  });

  it("puts its head over a menu's own header, titled as the page says, and leaves out what a button only draws", async () => {
    render(
      <>
        <Menu>
          <Menu.Trigger>
            <Button>any</Button>
          </Menu.Trigger>
          <Menu.Content title="Outcome" header={<input type="search" aria-label="Search outcome values" />}>
            <Menu.Item>Succeeded</Menu.Item>
          </Menu.Content>
        </Menu>
        <Menu>
          <Menu.Trigger>
            <Button>
              <span aria-hidden="true">N</span>Northwind Labs
            </Button>
          </Menu.Trigger>
          <Menu.Content>
            <Menu.Item>Organization settings</Menu.Item>
          </Menu.Content>
        </Menu>
      </>,
    );
    await userEvent.click(screen.getByRole("button", { name: "any" }));
    const search = await screen.findByRole("searchbox", { name: "Search outcome values" });
    expect(handle()).toHaveTextContent("Outcome");
    expect(handle().compareDocumentPosition(search) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    act(() => void closeTopLayer());
    await waitFor(() => expect(layers()).toHaveLength(0));
    await userEvent.click(screen.getByRole("button", { name: "Northwind Labs" }));
    expect(handle().textContent).toBe("Northwind Labs");
  });

  it("opens a row's menu without a name of its own", async () => {
    render(
      <Menu openOn="context">
        <Menu.Trigger>
          <div>
            <button type="button">checkout-web</button>
          </div>
        </Menu.Trigger>
        <Menu.Content>
          <Menu.Item>Archive</Menu.Item>
        </Menu.Content>
      </Menu>,
    );
    fireEvent.contextMenu(screen.getByRole("button", { name: "checkout-web" }));
    await screen.findByRole("menu");
    expect(handle()).toHaveTextContent("");
  });
});

describe("a popover on a phone", () => {
  beforeEach(phone);
  afterEach(() => vi.restoreAllMocks());

  const filters = (
    <>
      <a href="#behind">Behind it</a>
      <Popover>
        <Popover.Trigger>
          <Button>Filters</Button>
        </Popover.Trigger>
        <Popover.Content title="Filters">
          <input aria-label="Find a filter" />
        </Popover.Content>
      </Popover>
    </>
  );

  it("keeps the focus and the reader inside, with a close button both can find", async () => {
    render(filters);
    const trigger = screen.getByRole("button", { name: "Filters" });
    await userEvent.click(trigger);
    const sheet = await screen.findByRole("dialog", { name: "Filters" });
    // By role, so what is hidden from a screen reader isn't found: the page is, the button isn't.
    await waitFor(() => expect(screen.queryByRole("link", { name: "Behind it" })).toBeNull());
    const close = within(sheet).getByRole("button", { name: "Close" });
    expect(close.closest("[aria-hidden=true]")).toBeNull();
    for (let i = 0; i < 6; i++) {
      await userEvent.tab();
      expect(sheet).toContainElement(document.activeElement as HTMLElement);
    }
    await userEvent.click(close);
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    await waitFor(() => expect(trigger).toHaveFocus());
    expect(screen.getByRole("link", { name: "Behind it" })).toBeInTheDocument();
  });
});

describe("an app that keeps its popups beside their buttons", () => {
  beforeEach(phone);
  afterEach(() => vi.restoreAllMocks());

  it("gets menus, selects and popovers without the sheet, its head or its hold on the page", async () => {
    render(
      <ThemeProvider sheetsOnPhone={false}>
        <a href="#behind">Behind it</a>
        {actions}
        <Select aria-label="Time range" options={[{ value: "1h", label: "1 hour" }]} />
        <Popover>
          <Popover.Trigger>
            <Button>Filters</Button>
          </Popover.Trigger>
          <Popover.Content title="Filters">Any</Popover.Content>
        </Popover>
      </ThemeProvider>,
    );
    const plain = (popup: HTMLElement) => {
      expect(document.querySelector("[data-layer-handle]")).toBeNull();
      expect(popup.className).not.toContain("phone-sheet");
      expect(popup.parentElement?.className).not.toContain("phone-sheet");
      expect(screen.getByRole("link", { name: "Behind it" })).toBeInTheDocument();
    };
    await userEvent.click(screen.getByRole("button", { name: "More actions" }));
    plain(await screen.findByRole("menu"));
    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
    await userEvent.click(screen.getByRole("combobox", { name: "Time range" }));
    await screen.findByRole("option", { name: "1 hour" });
    plain(document.querySelector<HTMLElement>("[data-select-popup]")!);
    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("option")).toBeNull());
    await userEvent.click(screen.getByRole("button", { name: "Filters" }));
    plain(await screen.findByRole("dialog", { name: "Filters" }));
    // Its title stays to be seen, as there is no head to say it.
    expect(screen.getByRole("heading", { name: "Filters" })).not.toHaveClass("max-sm:sr-only");
  });
});

describe("closeTopLayer", () => {
  it("closes only what lies on top, and says when nothing is open", async () => {
    render(
      <Dialog open defaultOpen title="Add member" onOpenChange={() => {}}>
        {actions}
      </Dialog>,
    );
    await userEvent.click(screen.getByRole("button", { name: "More actions" }));
    await screen.findByRole("menu");
    let closed = false;
    act(() => void (closed = closeTopLayer()));
    expect(closed).toBe(true);
    await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
    expect(screen.getByRole("dialog", { name: "Add member" })).toBeInTheDocument();
  });

  it("closes a list of choices before the dialog it stands in, and keeps the finger's motion", async () => {
    phone();
    render(
      <Dialog open title="Add member" onOpenChange={() => {}}>
        <Combobox aria-label="Member" options={[{ value: "ada", label: "Ada Okafor" }]} />
      </Dialog>,
    );
    await userEvent.click(screen.getByRole("combobox", { name: "Member" }));
    await screen.findByRole("option", { name: "Ada Okafor" });
    document.documentElement.setAttribute("data-k-pointer", "");
    expect(hasTopLayer()).toBe(true);
    act(() => void closeTopLayer());
    await waitFor(() => expect(screen.queryByRole("option")).toBeNull());
    expect(screen.getByRole("dialog", { name: "Add member" })).toBeInTheDocument();
    expect(document.documentElement).toHaveAttribute("data-k-pointer");
    vi.restoreAllMocks();
  });

  it("leaves the page to the back gesture when nothing is open", () => {
    expect(hasTopLayer()).toBe(false);
    expect(closeTopLayer()).toBe(false);
  });
});

describe("beyond a phone", () => {
  it("a menu has no head to drag it by", async () => {
    render(actions);
    await userEvent.click(screen.getByRole("button", { name: "More actions" }));
    await screen.findByRole("menu");
    expect(document.querySelector("[data-layer-handle]")).toBeNull();
  });
});
