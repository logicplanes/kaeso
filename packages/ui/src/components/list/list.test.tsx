import { createRef, useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import { renderToString } from "react-dom/server";
import { hydrateRoot } from "react-dom/client";
import userEvent from "@testing-library/user-event";
import { List, SelectionAction, SelectionBar } from "./list.js";
import { GutterContent, InsetContent } from "../../utils/inset.js";
import { Empty } from "../empty/empty.js";
import { Dialog } from "../dialog/dialog.js";
import { Menu } from "../menu/menu.js";
import { Button } from "../button/button.js";
import { icons } from "../../icons/vocabulary.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { phone } from "../../../test/phone.js";

const css = readFileSync(join(__dirname, "../../styles/kaeso.css"), "utf8");

const items = ["checkout-web", "checkout-worker", "ci-runner"].map((n) => ({ id: n, title: n }));

describe("List", () => {
  it("is a raised card in a padded column", () => {
    const { rerender } = render(<List aria-label="Keys" items={items} />);
    expect(screen.getByRole("grid")).not.toHaveClass("rounded-group");
    rerender(
      <InsetContent>
        <List aria-label="Keys" items={items} />
      </InsetContent>,
    );
    expect(screen.getByRole("grid")).toHaveClass("rounded-group");
  });
  it("first in a settings column, starts 24px under the header like a filter row, not 8px", () => {
    const { rerender } = render(
      <InsetContent>
        <List aria-label="Keys" items={items} />
      </InsetContent>,
    );
    expect(screen.getByRole("grid")).toHaveClass("first:mt-16");
    rerender(<List aria-label="Keys" items={items} />);
    expect(screen.getByRole("grid")).not.toHaveClass("first:mt-16");
  });
  it("lets a description under the title wrap in a card, and keeps one line by default", () => {
    const items = [{ id: "dev", title: "Developer", subtitle: "Builds with the project's models, keys and logs." }];
    const { rerender } = render(
      <InsetContent>
        <List aria-label="Roles" items={items} wrapSubtitle />
      </InsetContent>,
    );
    const description = screen.getByText("Builds with the project's models, keys and logs.");
    expect(description).toHaveClass("text-pretty");
    expect(description).not.toHaveClass("truncate");
    expect(screen.getByRole("gridcell")).toHaveClass("min-h-56", "py-8");
    rerender(
      <InsetContent>
        <List aria-label="Roles" items={items} />
      </InsetContent>,
    );
    expect(screen.getByText("Builds with the project's models, keys and logs.")).toHaveClass("truncate");
    expect(screen.getByRole("gridcell")).toHaveClass("min-h-56", "py-8");
  });
  it("keeps the date column on a row without a date, so every row's metadata ends on the same line", () => {
    render(
      <List
        aria-label="Models"
        items={[
          { id: "a", title: "Claude Haiku 5.5", meta: <span>messages</span>, date: "Oct 2026" },
          { id: "b", title: "TTS-1", meta: <span>responses</span> },
        ]}
      />,
    );
    const [dated, undated] = screen.getAllByRole("gridcell");
    expect(undated!.lastElementChild!.className).toBe(dated!.lastElementChild!.className);
    expect(undated!.lastElementChild).toHaveTextContent(/^$/);
  });

  it("leaves the date column out of a list where no row has a date", () => {
    render(<List aria-label="Keys" items={[{ id: "a", title: "checkout-web", meta: <span>Expires in 30 days</span> }]} />);
    expect(screen.getByRole("gridcell").lastElementChild).toHaveTextContent("Expires in 30 days");
  });

  it("names its columns in a heading row above the rows, also over an empty list's faint rows", () => {
    const headings = { title: "Model", meta: "Price per 1M", date: "Released" };
    const { rerender } = render(<List aria-label="Models" headings={headings} items={[{ id: "a", title: "gpt-6-sol", meta: "$2 / $10", date: "Sep 2026" }]} />);
    expect(screen.getAllByRole("columnheader").map((h) => h.textContent)).toEqual(["Model", "Price per 1M", "Released"]);
    expect(screen.getAllByRole("columnheader")[2]!.style.minWidth).toBe("max(112px, var(--k-list-date, 0px))");
    expect(screen.getByRole("grid", { name: "Models" })).toHaveAttribute("aria-rowcount", "2");
    expect(screen.getAllByRole("row").map((row) => row.getAttribute("aria-rowindex"))).toEqual(["1", "2"]);
    rerender(<List aria-label="Models" headings={headings} items={[{ id: "a", title: "gpt-6-sol", meta: "$2 / $10" }]} />);
    expect(screen.getAllByRole("columnheader").map((h) => h.textContent)).toEqual(["Model", "Price per 1M"]);
    rerender(<List aria-label="Models" headings={headings} items={[]} empty="No models yet" />);
    expect(screen.getAllByRole("columnheader").map((h) => h.textContent)).toEqual(["Model", "Price per 1M", "Released"]);
    expect(screen.getAllByRole("columnheader")[0]!.compareDocumentPosition(screen.getByText("No models yet")) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    rerender(<List aria-label="Models" headings={headings} items={[]} empty="No models yet" ghost={false} />);
    expect(screen.queryByRole("columnheader")).not.toBeInTheDocument();
  });
  it("puts a leading avatar before the title", () => {
    render(<List aria-label="Members" items={[{ id: "ada", title: "Ada", leading: <span data-testid="avatar" /> }]} />);
    const cell = screen.getByRole("gridcell");
    expect(within(cell).getByTestId("avatar").compareDocumentPosition(within(cell).getByText("Ada")) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
  it("keeps a row plain that opens nothing in a list whose rows do, by pointer and by keyboard", async () => {
    const open = vi.fn();
    const user = userEvent.setup();
    render(
      <List
        aria-label="Keys"
        onOpen={(item) => open(item.id)}
        items={[
          { id: "maker", title: "Two of one maker", opens: false },
          { id: "first", title: "First" },
        ]}
      />,
    );
    const cell = (text: string) => screen.getByText(text).closest("[role=gridcell]")!;
    expect(cell("Two of one maker")).not.toHaveClass("cursor-pointer");
    expect(cell("First")).toHaveClass("cursor-pointer");
    await user.click(screen.getByText("Two of one maker"));
    await user.keyboard("{Enter}");
    expect(open).not.toHaveBeenCalled();
    await user.keyboard("{ArrowDown}{Enter}");
    expect(open.mock.calls).toEqual([["first"]]);
  });

  it("is a grid of one-cell rows", () => {
    render(<List aria-label="Keys" items={items} />);
    expect(within(screen.getByRole("grid", { name: "Keys" })).getAllByRole("gridcell")).toHaveLength(3);
  });
  it("selects with x and shows the selection bar with its count", async () => {
    render(<List aria-label="Keys" items={items} selectable selectionActions={<SelectionAction>Disable</SelectionAction>} />);
    screen.getAllByRole("gridcell")[0]!.focus();
    await userEvent.keyboard("j");
    await userEvent.keyboard("x");
    expect(screen.getAllByRole("gridcell")[1]).toHaveAttribute("aria-selected", "true");
    const bar = screen.getByRole("region", { name: "Selection" });
    expect(bar).toHaveTextContent("1 selected");
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("region", { name: "Selection" })).not.toBeInTheDocument();
  });
  it("hydrates a server render with rows already selected, then shows the selection bar", async () => {
    const list = <List aria-label="Keys" items={items} selectable selected={new Set(["ci-runner"])} />;
    const container = document.createElement("div");
    container.innerHTML = renderToString(list);
    document.body.append(container);
    const onRecoverableError = vi.fn();
    const root = await act(async () => hydrateRoot(container, list, { onRecoverableError }));
    expect(onRecoverableError).not.toHaveBeenCalled();
    expect(screen.getByRole("region", { name: "Selection" })).toHaveTextContent("1 selected");
    act(() => root.unmount());
    container.remove();
  });
  describe("with the checkbox in the picture's place", () => {
    afterEach(() => void vi.restoreAllMocks());
    const people = [
      { id: "elena", title: "elena@example.com", leading: <span data-testid="picture">E</span> },
      { id: "sam", title: "sam@example.com" },
    ];
    const show = (selected = new Set<string>()) =>
      render(
        <List aria-label="Invitations" headings={{ title: "Person" }} items={people} selectable selectOnLeading selected={selected} selectionBar={false} />,
      );
    const box = (name: string) => screen.getByRole("checkbox", { name: `Select ${name}` });

    it("keeps the picture until the box is wanted, and no empty column beside it", async () => {
      const onSelected = vi.fn();
      render(<List aria-label="Invitations" items={people} selectable selectOnLeading onSelectedChange={onSelected} selectionBar={false} />);
      // The box itself, not its stand-in, which would be gone by the click if the box arrived in between.
      await act(() => lazyModulesSettled());
      const picture = screen.getByTestId("picture").parentElement!;
      expect(picture).toHaveClass("group-hover/row:opacity-0", "group-focus-visible/row:opacity-0");
      const place = picture.parentElement!;
      expect(place).toHaveClass("relative");
      expect(place).toContainElement(box("elena@example.com"));
      expect(screen.getAllByRole("gridcell")[0]!.firstElementChild).toBe(place);
      await userEvent.click(box("elena@example.com"));
      expect(onSelected).toHaveBeenCalledWith(new Set(["elena"]));
      expect(picture).toHaveClass("opacity-0");
    });
    it("gives a row without a picture its box in a column of its own, and the headings none", () => {
      show();
      expect(screen.getAllByRole("gridcell")[1]!.firstElementChild).toContainElement(box("sam@example.com"));
      expect(screen.getByRole("columnheader", { name: "Person" }).previousElementSibling).toBeNull();
    });
    it("shows every box instead of the pictures once something is selected", () => {
      show(new Set(["sam"]));
      expect(screen.getByTestId("picture").parentElement).toHaveClass("opacity-0");
      expect(box("elena@example.com").closest(".absolute")).toHaveClass("opacity-100");
    });
    it("on a touch screen, draws the box instead of the picture", () => {
      phone();
      show();
      expect(screen.queryByTestId("picture")).not.toBeInTheDocument();
      expect(box("elena@example.com").closest(".absolute")).toBeNull();
    });
  });
  it("collapses a group from its header", async () => {
    render(<List aria-label="Keys" groups={[{ id: "active", title: "Active", items }]} />);
    await userEvent.click(screen.getByRole("button", { name: /Active/ }));
    expect(screen.queryAllByRole("gridcell").filter((c) => c.hasAttribute("data-row"))).toHaveLength(0);
  });
  it("keeps the selection without a floating bar when the host shows it", async () => {
    render(<List aria-label="Models" items={items} selectable selectionBar={false} />);
    // The row's checkbox loads on its own: a stand-in box taken before it arrives can be swapped out before the click lands.
    await act(() => lazyModulesSettled());
    await userEvent.click(screen.getByRole("checkbox", { name: "Select checkout-web" }));
    expect(screen.getAllByRole("gridcell")[0]).toHaveAttribute("aria-selected", "true");
    expect(screen.queryByRole("region", { name: "Selection" })).not.toBeInTheDocument();
  });
  it("shows loading rows, busy, until rows arrive", () => {
    const { rerender } = render(<List aria-label="Keys" items={[]} loading />);
    expect(screen.getByRole("grid", { name: "Keys" })).toHaveAttribute("aria-busy", "true");
    expect(screen.queryAllByRole("gridcell")).toHaveLength(0);
    rerender(<List aria-label="Keys" items={items} loading={false} />);
    expect(screen.getByRole("grid", { name: "Keys" })).not.toHaveAttribute("aria-busy");
    expect(screen.getAllByRole("gridcell")).toHaveLength(3);
  });
  it("shows its empty state when there are no rows, inside the card in a padded column", () => {
    const empty = <Empty size="md" title="No invitations yet" />;
    const { rerender } = render(<List aria-label="Invitations" items={[]} empty={empty} />);
    const grid = screen.getByRole("grid", { name: "Invitations" });
    expect(within(grid).getByText("No invitations yet")).toBeInTheDocument();
    expect(grid).not.toHaveClass("rounded-group");
    rerender(
      <InsetContent>
        <List aria-label="Invitations" items={[]} empty={empty} />
      </InsetContent>,
    );
    expect(screen.getByRole("grid", { name: "Invitations" })).toHaveClass("rounded-group");
    expect(within(screen.getByRole("grid", { name: "Invitations" })).getByText("No invitations yet")).toBeInTheDocument();
  });
  it("draws four faint, still rows of its own shape around an empty list's message on a page, none in a card, whose one row it is, and none in a sheet", () => {
    const faint = (c: HTMLElement) => [...c.querySelectorAll<HTMLElement>("[role=gridcell] > [aria-hidden]")];
    const empty = <Empty title="No keys yet" description="Apps send a key with every request." />;
    const { container, rerender } = render(<List aria-label="Keys" items={[]} empty={empty} />);
    expect(faint(container)).toHaveLength(4);
    const cell = screen.getByRole("heading", { name: "No keys yet" }).closest("[role=gridcell]")!;
    expect([...cell.children].findIndex((c) => !c.hasAttribute("aria-hidden"))).toBe(2);
    expect(faint(container)[0]).toHaveClass("px-gutter");
    expect(faint(container)[0]!.firstElementChild).toHaveClass("h-44", "row-rule");
    expect(faint(container).map((r) => r.style.opacity)).toEqual(["1", "1", String(2 / 3), String(1 / 3)]);
    expect(container.querySelector(".animate-skeleton")).toBeNull();
    expect(screen.getByRole("grid", { name: "Keys" })).not.toHaveAttribute("aria-busy");
    rerender(
      <InsetContent>
        <List aria-label="Keys" items={[]} empty={empty} />
      </InsetContent>,
    );
    expect(faint(container)).toHaveLength(0);
    expect(screen.queryByRole("heading", { name: "No keys yet" })).toBeNull();
    expect(screen.getByText("No keys yet").parentElement?.parentElement).toHaveClass("min-h-48", "px-20");
    rerender(
      <GutterContent>
        <List aria-label="Keys" items={[]} empty={empty} />
      </GutterContent>,
    );
    expect(faint(container)).toHaveLength(0);
    expect(screen.getByRole("heading", { name: "No keys yet" })).toBeInTheDocument();
  });
  it("shapes its faint rows like its real ones: a second line, badges, a date and a picture, or none", () => {
    const bars = (c: HTMLElement) => c.querySelector("[role=gridcell] > [aria-hidden]")!.firstElementChild!;
    const { container, rerender } = render(<List aria-label="Keys" items={[]} empty="No keys yet" />);
    expect(bars(container).querySelectorAll(".rounded-bar")).toHaveLength(3);
    for (const bar of bars(container).querySelectorAll(".rounded-bar")) expect(bar, "gives way in a short row").not.toHaveClass("shrink-0");
    rerender(<List aria-label="Keys" items={[]} empty="No keys yet" ghost={{ subtitle: false, date: false, meta: 2, leading: true }} />);
    expect(bars(container).querySelectorAll(".rounded-bar")).toHaveLength(1);
    expect(bars(container).querySelectorAll(".rounded-code")).toHaveLength(2);
    expect(bars(container).querySelectorAll(".rounded-avatar")).toHaveLength(1);
    rerender(<List aria-label="Keys" items={[]} empty="No keys yet" ghost={false} />);
    expect(container.querySelector("[role=gridcell] > [aria-hidden]")).toBeNull();
    expect(screen.getByText("No keys yet")).toBeInTheDocument();
  });
  it("loads in the shape its rows will have, on their hairlines and under the line of its headings, whose words come with the rows", () => {
    const { container, rerender } = render(<List aria-label="Keys" headings={{ title: "Key", date: "Last used" }} items={[]} loading ghost={{ meta: 1 }} />);
    const shapes = () => [...container.querySelectorAll<HTMLElement>("[aria-hidden].px-gutter > *")];
    expect(shapes()).toHaveLength(6);
    for (const row of shapes()) {
      expect(row).toHaveClass("h-44", "row-rule");
      expect(row.querySelectorAll(".rounded-code")).toHaveLength(1);
    }
    expect(container.querySelector(".rule-b")).toHaveClass("h-36");
    expect(screen.queryByRole("columnheader")).not.toBeInTheDocument();
    rerender(<List aria-label="Keys" headings={{ title: "Key", date: "Last used" }} items={items} />);
    expect(container.querySelector(".rule-b")).toHaveClass("h-36");
    expect(screen.getByRole("columnheader", { name: "Key" })).toBeInTheDocument();
  });
  it("shows the hand and answers a press only on a row that opens or that a click selects", () => {
    const row = () => screen.getAllByRole("gridcell")[0]!;
    const { rerender } = render(<List aria-label="People" items={items} />);
    expect(row()).not.toHaveClass("cursor-pointer");
    expect(row()).not.toHaveClass("active:bg-fill-2");
    expect(row()).toHaveClass("hover:bg-fill-1");
    rerender(<List aria-label="People" items={items} onOpen={() => {}} />);
    expect(row()).toHaveClass("cursor-pointer", "active:bg-fill-2");
    rerender(<List aria-label="People" items={items} selectable selected={new Set(["ci-runner"])} />);
    expect(row()).toHaveClass("cursor-pointer", "active:bg-fill-2");
  });
  it("counts a group's rows beside its title, unless the title says it already", () => {
    const { rerender } = render(<List aria-label="Tools" groups={[{ id: "a", title: "Archive", items }]} />);
    expect(screen.getByRole("button", { expanded: true })).toHaveAccessibleName("Archive 3");
    rerender(<List aria-label="Tools" groups={[{ id: "a", title: "Archive, 2 of 3 on", count: false, items }]} />);
    expect(screen.getByRole("button", { expanded: true })).toHaveAccessibleName("Archive, 2 of 3 on");
  });
  it("shows loading rows, not the empty state, while loading", () => {
    render(<List aria-label="Invitations" items={[]} loading empty={<Empty title="No invitations yet" />} />);
    expect(screen.queryByRole("heading", { name: "No invitations yet" })).not.toBeInTheDocument();
  });
  it("shows the empty state when every group is empty, and rows otherwise", () => {
    const { rerender } = render(<List aria-label="Keys" groups={[{ id: "active", title: "Active", items: [] }]} empty={<Empty title="No keys" />} />);
    expect(screen.getByRole("heading", { name: "No keys" })).toBeInTheDocument();
    rerender(<List aria-label="Keys" items={items} empty={<Empty title="No keys" />} />);
    expect(screen.queryByRole("heading", { name: "No keys" })).not.toBeInTheDocument();
  });
  it("caps both lines of a stacked row at the column's width so long titles truncate", () => {
    render(
      <InsetContent>
        <List
          aria-label="Members"
          items={[
            { id: "ada", title: "Ada Okafor-Lindqvist from the platform team", subtitle: "ada.okafor-lindqvist@northwind.example", meta: <span>Owner</span> },
          ]}
        />
      </InsetContent>,
    );
    expect(screen.getByText("Ada Okafor-Lindqvist from the platform team")).toHaveClass("max-w-full", "truncate");
    expect(screen.getByText("ada.okafor-lindqvist@northwind.example")).toHaveClass("max-w-full", "truncate");
  });
  it("gives controls in a selected row the on-fill material", () => {
    render(<List aria-label="Keys" items={items} selectable selected={new Set(["checkout-web"])} />);
    expect(screen.getAllByRole("gridcell")[0]).toHaveClass("controls-on-fill");
    expect(screen.getAllByRole("gridcell")[1]).not.toHaveClass("controls-on-fill");
  });
  it("is not a card in a dialog opened from a padded column", async () => {
    render(
      <InsetContent>
        <Dialog defaultOpen title="Add members">
          <List aria-label="People" items={items} />
        </Dialog>
      </InsetContent>,
    );
    expect(await screen.findByRole("grid", { name: "People" })).not.toHaveClass("rounded-group");
  });
  it("loads no checkbox for a list that isn't selectable", () => {
    render(<List aria-label="Keys" items={items} />);
    expect(screen.queryByRole("checkbox")).not.toBeInTheDocument();
  });
  it("opens no row from a menu its actions opened, by click or by Enter", async () => {
    const opened: string[] = [];
    const chosen: string[] = [];
    render(
      <List
        aria-label="Projects"
        onOpen={(item) => opened.push(item.id)}
        items={items.map((i) => ({
          ...i,
          actions: (
            <Menu>
              <Menu.Trigger>
                <Button variant="ghost" icon={icons.more} aria-label={`Actions for ${i.id}`} size="xs" />
              </Menu.Trigger>
              <Menu.Content>
                <Menu.Item onClick={() => chosen.push(i.id)}>Make default</Menu.Item>
              </Menu.Content>
            </Menu>
          ),
        }))}
      />,
    );
    await userEvent.click(screen.getByRole("button", { name: "Actions for ci-runner" }));
    await userEvent.click(await screen.findByRole("menuitem", { name: "Make default" }));
    await userEvent.click(screen.getByRole("button", { name: "Actions for checkout-web" }));
    (await screen.findByRole("menuitem", { name: "Make default" })).focus();
    await userEvent.keyboard("{Enter}");
    expect(chosen).toEqual(["ci-runner", "checkout-web"]);
    expect(opened).toEqual([]);
    await userEvent.click(screen.getByText("checkout-worker"));
    expect(opened).toEqual(["checkout-worker"]);
  });
  it("keeps a row's actions in view while their menu is open, and its metadata at all times", async () => {
    render(
      <List
        aria-label="Projects"
        items={items.map((i) => ({
          ...i,
          meta: <span>{`Metadata of ${i.id}`}</span>,
          actions: (
            <Menu>
              <Menu.Trigger>
                <Button variant="ghost" icon={icons.more} aria-label={`Actions for ${i.id}`} size="xs" />
              </Menu.Trigger>
              <Menu.Content>
                <Menu.Item>Make default</Menu.Item>
              </Menu.Content>
            </Menu>
          ),
        }))}
      />,
    );
    const open = css.match(/@custom-variant row-menu-open \(:where\((.+)\) &\);/)![1]!;
    const trigger = screen.getByRole("button", { name: "Actions for ci-runner" });
    const row = trigger.closest("[data-row]")!;
    expect(row.matches(open)).toBe(false);
    await userEvent.click(trigger);
    await screen.findByRole("menuitem", { name: "Make default" });
    expect(row.matches(open)).toBe(true);
    expect(screen.getByText("checkout-web").closest("[data-row]")!.matches(open)).toBe(false);
    expect(trigger.parentElement).toHaveClass("row-menu-open:opacity-100");
    // The metadata is badges that explain themselves under the pointer, so nothing hides it or lies over it.
    const metadata = screen.getByText("Metadata of ci-runner").parentElement!;
    expect(metadata.className).not.toMatch(/opacity-0/);
    expect(metadata.compareDocumentPosition(trigger) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    for (let el = trigger.parentElement; el && el !== row; el = el.parentElement) expect(el).not.toHaveClass("absolute");
  });
  it("wide, keeps the actions in a column as wide in rows without any, so the metadata before it lines up", () => {
    const spy = vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(900);
    const rect = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      return new DOMRect(0, 0, this.hasAttribute("data-list-actions") ? 27.5 : 0, 0);
    });
    render(
      <List
        aria-label="Keys"
        headings={{ title: "Name", meta: "State" }}
        items={[
          { id: "a", title: "checkout-web", meta: <span>Active</span>, actions: <button type="button">More</button> },
          { id: "b", title: "ci-runner", meta: <span>Archived</span> },
        ]}
      />,
    );
    expect(screen.getByRole("grid").style.getPropertyValue("--k-list-actions")).toBe("28px");
    for (const before of ["Active", "Archived", "State"]) {
      const text = screen.getByText(before);
      const cell = before === "State" ? text : text.parentElement!;
      expect((cell.nextElementSibling as HTMLElement).style.minWidth, before).toBe("var(--k-list-actions, 0px)");
      expect(cell.nextElementSibling, "under a finger they close the row, over the headings too").toHaveClass("coarse:order-last");
    }
    rect.mockRestore();
    spy.mockRestore();
  });
  it("wide, keeps the dates in a column that holds a full date in every language, so the metadata before it lines up", () => {
    const spy = vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(900);
    render(
      <List
        aria-label="Members"
        items={[
          { id: "a", title: "Ada Okafor", meta: <span>Inhaber</span>, date: "2. Juli 2026" },
          { id: "b", title: "Lin Park", meta: <span>Entwickler</span>, date: "20. Sept. 2026" },
        ]}
      />,
    );
    for (const date of ["2. Juli 2026", "20. Sept. 2026"]) {
      const column = screen.getByText(date).parentElement!;
      expect(column).toHaveClass("text-right", "shrink-0");
      expect(column.style.minWidth).toBe("max(112px, var(--k-list-date, 0px))");
    }
    spy.mockRestore();
  });
  it("wide, gives every row's date the width of the widest, so a longer date doesn't push its row's badges out of line", () => {
    const offset = vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(900);
    const rect = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      const width = this.dataset.listDate !== undefined ? (this.textContent ?? "").length * 7.25 : 0;
      return { width, height: 0, top: 0, left: 0, right: width, bottom: 0, x: 0, y: 0, toJSON: () => ({}) } as DOMRect;
    });
    render(
      <List
        aria-label="Members"
        items={[
          { id: "a", title: "Ada Okafor", meta: <span>Owner</span>, date: "Joined 2 Jul 2026" },
          { id: "b", title: "Jonas Weber", meta: <span>Member</span>, date: "Joined 15 Oct 2026" },
        ]}
      />,
    );
    expect(screen.getByRole("grid", { name: "Members" }).style.getPropertyValue("--k-list-date")).toBe("131px");
    rect.mockRestore();
    offset.mockRestore();
  });
  it("wide, widens every row's date when one grows without the list rendering again, such as a time that ticks", async () => {
    const offset = vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(900);
    const rect = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      const width = this.dataset.listDate !== undefined ? (this.textContent ?? "").length * 7.25 : 0;
      return { width, height: 0, top: 0, left: 0, right: width, bottom: 0, x: 0, y: 0, toJSON: () => ({}) } as DOMRect;
    });
    let tick: (text: string) => void = () => {};
    function LastUsed() {
      const [text, setText] = useState("Used 2 min ago");
      tick = setText;
      return <>{text}</>;
    }
    render(<List aria-label="Links" items={[{ id: "a", title: "Northwind usage", meta: <span>Members</span>, date: <LastUsed /> }]} />);
    const grid = screen.getByRole("grid", { name: "Links" });
    expect(grid.style.getPropertyValue("--k-list-date")).toBe("102px");
    act(() => tick("Used 3 weeks ago"));
    await waitFor(() => expect(grid.style.getPropertyValue("--k-list-date")).toBe("116px"));
    rect.mockRestore();
    offset.mockRestore();
  });
  it("comfortable: 64px rows with the subtitle under the title, also on the panel", () => {
    render(<List aria-label="Members" density="comfortable" items={[{ id: "ada", title: "Ada Okafor", subtitle: "ada@example.com", date: "16 Jul 2026" }]} />);
    const row = screen.getByRole("gridcell");
    expect(row).toHaveClass("min-h-64");
    expect(screen.getByText("Ada Okafor").parentElement).toHaveClass("flex-col");
    expect(screen.getByText("Ada Okafor").parentElement).toContainElement(screen.getByText("ada@example.com"));
  });

  it("narrow, puts every row's subtitle under its title, also where the row has no metadata", () => {
    const offset = vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(390);
    render(
      <List
        aria-label="Activity"
        density="comfortable"
        wrapSubtitle
        items={[
          { id: "a", title: "patch_org_project_key", subtitle: "Done 3 h ago", meta: "key_01" },
          { id: "b", title: "get_me", subtitle: "Done 6 h ago" },
        ]}
      />,
    );
    expect(screen.getByText("Done 3 h ago")).toHaveClass("text-pretty");
    expect(screen.getByText("Done 6 h ago")).toHaveClass("text-pretty");
    expect(screen.getByText("get_me").parentElement).toHaveClass("flex-col");
    offset.mockRestore();
  });
  it("comfortable, on a phone: badges stand over the date at the row's end, and a wrapping subtitle puts both under it", () => {
    const rect = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue({ width: 390, height: 44 } as DOMRect);
    const offset = vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(390);
    const client = vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(390);
    const items = [{ id: "ada", title: "Ada Okafor", subtitle: "ada@example.com", meta: <span>Owner</span>, date: "16 Jul 2026" }];
    const { rerender } = render(<List aria-label="Members" density="comfortable" items={items} />);
    const end = screen.getByText("16 Jul 2026").parentElement;
    expect(end).toHaveClass("items-end", "flex-col");
    expect(end).toContainElement(screen.getByText("Owner"));
    rerender(<List aria-label="Members" density="comfortable" wrapSubtitle items={items} />);
    expect(screen.getByText("16 Jul 2026").parentElement).not.toHaveClass("flex-col");
    rect.mockRestore();
    offset.mockRestore();
    client.mockRestore();
  });

  it("on a phone, says each row in two lines on both sides, under one line that names the figure", () => {
    phone();
    const offset = vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(390);
    const items = [
      {
        id: "web",
        title: "checkout-web",
        subtitle: "sk-kso-1a2b",
        meta: <span>$5.89</span>,
        date: "Used yesterday",
        actions: <button type="button">More</button>,
      },
    ];
    const headings = { title: "Key", meta: "Owner and cost", date: "Last used" };
    const { rerender } = render(<List aria-label="Keys" items={items} headings={{ ...headings, phone: "Cost, 30 days" }} />);
    const end = screen.getByText("Used yesterday").parentElement;
    expect(end).toHaveClass("items-end", "flex-col");
    expect(end).toContainElement(screen.getByText("$5.89"));
    expect(screen.getAllByRole("columnheader").map((h) => h.textContent)).toEqual(["Key", "Cost, 30 days"]);
    // Without a name for the figure a phone draws no headings.
    rerender(<List aria-label="Keys" items={items} headings={headings} />);
    expect(screen.queryByRole("columnheader")).toBeNull();
    // What needs the row's width, such as a meter, takes a line of its own under the text.
    rerender(<List aria-label="Keys" stackOnPhone items={items} />);
    expect(screen.getByText("$5.89").parentElement).not.toContainElement(screen.queryByText("checkout-web"));
    expect(screen.getByText("Used yesterday").closest(".flex-wrap")).toContainElement(screen.getByText("$5.89"));
    offset.mockRestore();
    vi.restoreAllMocks();
  });

  it("narrow (a phone), puts a row's metadata and date on a line under its title, and grows to hold them", () => {
    const rows = [{ id: "a", title: "shell-invitee@example.com", subtitle: "Invited by Ada", meta: <span>Accepted</span>, date: "Sent 13 Oct 2026" }];
    const spy = vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(360);
    const { unmount } = render(<List aria-label="Invitations" items={rows} />);
    const cell = screen.getByRole("gridcell");
    expect(cell).toHaveClass("min-h-56");
    const column = within(cell).getByText("Sent 13 Oct 2026").closest(".flex-col");
    expect(column).toContainElement(within(cell).getByText("shell-invitee@example.com"));
    expect(column).toContainElement(within(cell).getByText("Accepted"));
    // A long value and date wrap onto a second line rather than clip the value.
    const line = within(cell).getByText("Accepted").parentElement?.parentElement;
    expect(line).toHaveClass("flex-wrap", "min-h-24");
    expect(line).not.toHaveClass("h-24");
    // Without actions the title and its subtitle keep the whole width, with no gap held for them.
    expect(screen.getByText("Invited by Ada")).not.toHaveClass("col-span-2");
    expect(screen.getByText("Invited by Ada").closest(".grid")).toHaveClass("grid-cols-1");
    unmount();
    const withActions = [{ ...rows[0]!, actions: <button type="button">Copy</button> }];
    const { unmount: gone } = render(<List aria-label="Invitations" items={withActions} />);
    const actions = screen.getByRole("button", { name: "Copy" }).parentElement!;
    expect(actions).toHaveClass("shrink-0", "h-24");
    expect(actions.previousElementSibling).toContainElement(screen.getByText("shell-invitee@example.com"));
    expect(actions.parentElement?.nextElementSibling).toContainElement(screen.getByText("Accepted"));
    // The actions sit beside the title alone; the subtitle under them takes the row's whole width.
    expect(actions.parentElement).toHaveClass("grid", "grid-cols-row-actions");
    expect(actions).toHaveClass("col-start-2", "row-start-1");
    expect(screen.getByText("Invited by Ada")).toHaveClass("col-span-2");
    gone();
    // A trailing avatar sits beside the title too, instead of wrapping onto a line of its own after a long date.
    const owned = [{ ...rows[0]!, avatar: <span data-testid="owner" /> }];
    const { unmount: away } = render(<List aria-label="Invitations" items={owned} />);
    const owner = screen.getByTestId("owner").parentElement!.parentElement!;
    expect(owner).toHaveClass("col-start-2", "row-start-1");
    expect(owner.parentElement?.nextElementSibling).not.toContainElement(screen.getByTestId("owner"));
    away();
    spy.mockReturnValue(900);
    render(<List aria-label="Invitations" items={rows} />);
    expect(screen.getByRole("gridcell")).not.toHaveClass("min-h-56");
    spy.mockRestore();
  });
});

describe("List on the gutter", () => {
  it("puts every row's fill and every group header on the 24px gutter, and their content 12px inside", () => {
    render(<List aria-label="Keys" groups={[{ id: "active", title: "Active", items }]} />);
    const header = screen.getByRole("button", { name: /Active/ });
    expect(header.closest("[role=row]")).toHaveClass("px-gutter");
    expect(header).toHaveClass("px-12");
    const row = screen.getByRole("gridcell", { name: /checkout-web/ });
    expect(row.parentElement).toHaveClass("px-gutter");
    expect(row).toHaveClass("px-12", "row-rule");
    expect(row).not.toHaveClass("rounded-item");
    expect(row.className).not.toMatch(/(^| )-m[lrx]-/);
  });
  it("uses a dialog's own 24px padding as its gutter instead of adding a second one", () => {
    render(
      <Dialog open title="Add models">
        <List aria-label="Keys" groups={[{ id: "active", title: "Active", items }]} />
      </Dialog>,
    );
    expect(screen.getByRole("gridcell", { name: /checkout-web/ }).parentElement).toHaveClass("px-0");
    expect(screen.getByRole("button", { name: /Active/ }).closest("[role=row]")).toHaveClass("px-0");
  });
  it("pads rows in a group by the group's 20px instead", () => {
    render(
      <InsetContent>
        <List aria-label="Keys" items={items} />
      </InsetContent>,
    );
    const row = screen.getByRole("gridcell", { name: /checkout-web/ });
    expect(row.parentElement).toHaveClass("px-0");
    expect(row).toHaveClass("px-20");
  });
});

describe("List contrast", () => {
  it("lifts a selected row's id to the secondary text color, which stays readable on the selected fill", () => {
    render(
      <List aria-label="Keys" items={[{ id: "a", title: "checkout-web", displayId: "key_01" }]} selectable selected={new Set(["a"])} selectionBar={false} />,
    );
    expect(screen.getByText("key_01")).toHaveClass("text-fg-secondary");
  });
});

describe("SelectionBar", () => {
  it("forwards its ref to the selection region and clears from its button", async () => {
    const ref = createRef<HTMLDivElement>();
    const onClear = vi.fn();
    render(
      <SelectionBar ref={ref} count={2} onClear={onClear}>
        <SelectionAction onClick={vi.fn()}>Revoke</SelectionAction>
      </SelectionBar>,
    );
    const region = screen.getByRole("region", { name: "Selection" });
    expect(ref.current).toBe(region);
    expect(region).toHaveTextContent("2 selected");
    await userEvent.click(within(region).getByRole("button", { name: "Clear selection" }));
    expect(onClear).toHaveBeenCalledOnce();
  });
});

describe("SelectionAction", () => {
  it("forwards its ref to its button", async () => {
    const ref = createRef<HTMLButtonElement>();
    const onClick = vi.fn();
    render(
      <SelectionAction ref={ref} onClick={onClick} danger>
        Revoke
      </SelectionAction>,
    );
    expect(ref.current).toBe(screen.getByRole("button", { name: "Revoke" }));
    await userEvent.click(ref.current!);
    expect(onClick).toHaveBeenCalledOnce();
  });
});

describe("List figures", () => {
  it("holds a row's icon and leading avatar on its title's line when the row has more than one, and centred when it has one", () => {
    const rows = [
      { id: "budget", title: "Spend budget", glyph: <svg data-testid="icon" />, meta: <span>$10 of $90</span>, date: "Resets 1 Jan" },
      { id: "ada", title: "Ada Okafor", leading: <span data-testid="avatar" />, meta: <span>Admin</span> },
    ];
    const spy = vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(360);
    const { unmount } = render(<List aria-label="Limits" items={rows} />);
    expect(screen.getByTestId("icon").parentElement).toHaveClass("self-start", "mt-2");
    expect(screen.getByTestId("avatar").parentElement).toHaveClass("self-start");
    unmount();
    spy.mockReturnValue(1200);
    render(<List aria-label="Limits" items={rows} />);
    expect(screen.getByTestId("icon").parentElement).not.toHaveClass("self-start");
    expect(screen.getByTestId("avatar").parentElement).not.toHaveClass("self-start");
    spy.mockRestore();
  });
  it("sets a date naming a version as written, beside dates in tabular figures, on wide and narrow rows", () => {
    const items = [
      { id: "a", title: "First", date: "Updated to 40.4.3-rc.1" },
      { id: "b", title: "Second", date: "13 Oct" },
    ];
    const { unmount } = render(<List aria-label="Updates" items={items} />);
    expect(screen.getByText("Updated to 40.4.3-rc.1").parentElement).not.toHaveClass("tabular");
    expect(screen.getByText("13 Oct").parentElement).toHaveClass("tabular");
    unmount();
    const spy = vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(360);
    render(<List aria-label="Updates" items={items.map((i) => ({ ...i, meta: <span>Done</span> }))} />);
    expect(screen.getByText("Updated to 40.4.3-rc.1")).not.toHaveClass("tabular");
    expect(screen.getByText("13 Oct")).toHaveClass("tabular");
    spy.mockRestore();
  });
});

describe("a subtitle beside its title", () => {
  it("steps aside once the meta and the date leave it too little room to read, instead of showing a sliver", () => {
    const rows = [{ id: "budget", title: "Spend budget", subtitle: "Per month · All models", meta: <span>$10.74 of $90.00</span>, date: "Resets 1 Jan 2027" }];
    render(<List aria-label="Limits" items={rows} />);
    const subtitle = screen.getByText("Per month · All models");
    // The room is a container 0px wide at rest that takes what the row leaves; under 4rem the words hide, as a table drops a column.
    expect(subtitle.parentElement).toHaveClass("subtitle-room", "min-w-0", "flex-1", "basis-0");
    expect(subtitle).toHaveClass("block", "subtitle-sliver:invisible");
    expect(css).toMatch(/@custom-variant subtitle-sliver \(@container subtitle \(width < 4rem\)\);/);
    expect(css).toMatch(/@utility subtitle-room \{\s*container: subtitle \/ inline-size;/);
  });

  it("stays whole when it must, and the title gives way", () => {
    render(<List aria-label="Keys" keepSubtitle items={[{ id: "a", title: "checkout-worker", subtitle: "KtppSv…KwKG" }]} />);
    const subtitle = screen.getByText("KtppSv…KwKG");
    // Never narrower than what it holds, so the title is what shrinks.
    expect(subtitle).toHaveClass("min-w-min", "whitespace-nowrap");
    expect(subtitle).not.toHaveClass("truncate");
    expect(screen.getByText("checkout-worker")).toHaveClass("min-w-0", "shrink", "truncate");
  });

  it("puts a note under both in a row no taller for it, and leaves it out where the row has its second line already", () => {
    const items = [
      { id: "a", title: "checkout-web", subtitle: "1rl3Rs…GfOZ" },
      { id: "b", title: "checkout-worker", subtitle: "KtppSv…KwKG", note: "Platform API" },
    ];
    const { rerender } = render(<List aria-label="Keys" keepSubtitle items={items} />);
    const note = screen.getByText("Platform API");
    expect(note.parentElement).toContainElement(screen.getByText("KtppSv…KwKG"));
    expect(note.parentElement).toHaveClass("flex-col");
    const [plain, noted] = screen.getAllByRole("gridcell");
    expect(noted?.className).toBe(plain?.className);
    rerender(<List aria-label="Keys" keepSubtitle density="comfortable" items={items} />);
    expect(screen.queryByText("Platform API")).toBeNull();
  });

  it("draws its rows on a surface of their own when asked, outside a settings section too", () => {
    render(<List aria-label="Instances" inset items={[{ id: "a", title: "Work", subtitle: "kaeso.example.com" }]} />);
    expect(screen.getByRole("grid", { name: "Instances" })).toHaveClass("rounded-group", "shadow-xs");
    expect(screen.getByRole("row")).toHaveTextContent("Workkaeso.example.com");
  });

  it("loads more under its rows, moves to the first new one and counts rows, not the headings that came with them", async () => {
    const user = userEvent.setup();
    const day = (id: string, ...rows: string[]) => ({ id, title: id, items: rows.map((r) => ({ id: r, title: r })) });
    const props = { "aria-label": "Audit log", hasMore: true, onLoadMore: () => {} };
    const { rerender } = render(<List {...props} groups={[day("Today", "Key added")]} />);
    await user.click(screen.getByRole("button", { name: "Load more" }));
    rerender(<List {...props} groups={[day("Today", "Key added")]} loadingMore />);
    rerender(<List {...props} groups={[day("Today", "Key added", "Prompt added"), day("Yesterday", "Limit changed")]} hasMore={false} />);
    expect(screen.getByText("Prompt added").closest("[data-index]")).toHaveFocus();
    expect(screen.getByRole("status")).toHaveTextContent("2 more rows loaded; all rows shown");
  });

  it("keeps the row whose detail is open marked, as a table does", () => {
    render(
      <List
        aria-label="Keys"
        items={[
          { id: "a", title: "checkout-web" },
          { id: "b", title: "ci-runner" },
        ]}
        activeRowId="b"
        onOpen={() => {}}
      />,
    );
    const [web, ci] = screen.getAllByRole("gridcell");
    expect(ci).toHaveAttribute("aria-current", "true");
    expect(ci).toHaveClass("bg-fill-2");
    expect(web).not.toHaveAttribute("aria-current");
    expect(web).not.toHaveClass("bg-fill-2");
  });
});
