import axe from "axe-core";
import { describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { DataTable } from "./data-table.js";
import { col } from "./columns.js";
import { InsetContent } from "@logicplanes/taso/utils";
import { Menu } from "../menu/index.js";

type Row = { id: string; key: string; at: string; cost: string };
const rows: Row[] = [
  { id: "a", key: "checkout-web", at: "2026-10-12T14:13:25.423Z", cost: "0.0320" },
  { id: "b", key: "ci-runner", at: "2026-10-12T13:01:00.000Z", cost: "0.0007" },
  { id: "c", key: "staging", at: "2026-10-11T09:40:00.000Z", cost: "1.2000" },
];
const columns = [
  col.date<Row>({ id: "at", header: "Time", size: 160 }, (r) => r.at),
  col.text<Row>({ id: "key", header: "Key", size: 160 }, (r) => r.key),
  col.custom<Row, string>(
    { id: "open", header: "Open", size: 120 },
    (r) => r.id,
    (v) => (
      <>
        <button type="button">Copy {v}</button>
        <button type="button">Share {v}</button>
      </>
    ),
  ),
  col.money<Row>({ id: "cost", header: "Cost", size: 120 }, (r) => r.cost, { decimals: 4 }),
];
const row = (name: string) => screen.getByText(name).closest<HTMLElement>("[role=row]")!;

describe("DataTable keyboard model", () => {
  it("is a grid with one tab stop: header buttons and row controls stay out of the tab order", async () => {
    const user = userEvent.setup();
    render(
      <>
        <DataTable aria-label="Keys" data={rows} columns={columns} getRowId={(r) => r.id} selectable onRowClick={() => undefined} />
        <button type="button">After</button>
      </>,
    );
    const table = screen.getByRole("grid", { name: "Keys" });
    expect(table).toHaveAttribute("aria-multiselectable", "true");
    expect(within(table).getAllByRole("gridcell").length).toBeGreaterThan(0);
    expect(within(table).queryAllByRole("cell")).toHaveLength(0);
    expect(row("checkout-web")).toHaveAttribute("aria-selected", "false");
    await user.tab();
    expect(row("checkout-web")).toHaveFocus();
    await user.tab();
    expect(screen.getByRole("button", { name: "After" })).toHaveFocus();
    for (const el of table.querySelectorAll<HTMLElement>("button, [role=checkbox], [role=separator]")) expect(el).toHaveAttribute("tabindex", "-1");
  });

  it("names row checkboxes after the first text column, not the timestamp before it", () => {
    render(<DataTable aria-label="Keys" data={rows} columns={columns} getRowId={(r) => r.id} selectable />);
    expect(screen.getByRole("checkbox", { name: "Select ci-runner" })).toBeInTheDocument();
  });

  it("reaches the header from the first row, moves along it, resizes with Shift, and comes back down", async () => {
    const user = userEvent.setup();
    render(<DataTable aria-label="Keys" data={rows} columns={columns} getRowId={(r) => r.id} selectable onRowClick={() => undefined} />);
    row("checkout-web").focus();
    await user.keyboard("{ArrowUp}");
    const selectAll = screen.getByRole("checkbox", { name: "Select all rows" });
    expect(selectAll).toHaveFocus();
    expect(selectAll).toHaveAttribute("tabindex", "0");
    expect(row("checkout-web")).toHaveAttribute("tabindex", "-1");
    await user.keyboard("{ArrowRight}");
    expect(screen.getByRole("button", { name: "Time" })).toHaveFocus();
    await user.keyboard("{End}");
    expect(screen.getByRole("button", { name: "Cost" })).toHaveFocus();
    await user.keyboard("{ArrowRight}");
    expect(screen.getByRole("button", { name: "Cost" })).toHaveFocus();
    await user.keyboard("{Home}");
    expect(selectAll).toHaveFocus();
    await user.keyboard("{ArrowLeft}");
    expect(selectAll).toHaveFocus();
    await user.keyboard("{Shift>}{ArrowRight}{/Shift}");
    expect(selectAll).toHaveFocus();
    await user.keyboard("{ArrowRight}{Alt>}{ArrowRight}{/Alt}");
    expect(screen.getByRole("button", { name: "Time" })).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(row("checkout-web")).toHaveFocus();
  });

  it("selects ranges with Shift and the arrows, everything with mod A, and clears with Escape", async () => {
    const user = userEvent.setup();
    const onSelectionChange = vi.fn();
    render(
      <DataTable
        aria-label="Keys"
        data={rows}
        columns={columns}
        getRowId={(r) => r.id}
        selectable
        onSelectionChange={onSelectionChange}
        onRowClick={() => undefined}
      />,
    );
    row("checkout-web").focus();
    await user.keyboard("{Shift>}{ArrowDown}{ArrowDown}{/Shift}");
    expect(onSelectionChange).toHaveBeenLastCalledWith({ a: true, b: true, c: true });
    expect(row("staging")).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(onSelectionChange).toHaveBeenLastCalledWith({});
    await user.keyboard("{Control>}a{/Control}");
    expect(onSelectionChange).toHaveBeenLastCalledWith({ a: true, b: true, c: true });
    await user.keyboard("{Escape}x");
    expect(onSelectionChange).toHaveBeenLastCalledWith({ c: true });
    await user.keyboard("{PageUp}{PageUp}");
    expect(row("checkout-web")).toHaveFocus();
    await user.keyboard("{Shift>}x{/Shift}");
    expect(onSelectionChange).toHaveBeenLastCalledWith({ c: true });
  });

  it("enters a row's controls with the right arrow and comes back with the left arrow or Escape", async () => {
    const user = userEvent.setup();
    render(<DataTable aria-label="Keys" data={rows} columns={columns} getRowId={(r) => r.id} onRowClick={() => undefined} />);
    row("ci-runner").focus();
    await user.keyboard("{ArrowRight}");
    expect(screen.getByRole("button", { name: "Copy b" })).toHaveFocus();
    await user.keyboard("{ArrowRight}");
    expect(screen.getByRole("button", { name: "Share b" })).toHaveFocus();
    await user.keyboard("{ArrowRight}{ArrowLeft}");
    expect(screen.getByRole("button", { name: "Copy b" })).toHaveFocus();
    await user.keyboard("{ArrowLeft}");
    expect(row("ci-runner")).toHaveFocus();
    await user.keyboard("{ArrowRight}{Escape}");
    expect(row("ci-runner")).toHaveFocus();
    await user.keyboard("{ArrowRight}{Control>}{ArrowLeft}{/Control}");
    expect(screen.getByRole("button", { name: "Copy b" })).toHaveFocus();
  });

  it("marks the open row as current, and stays a plain table when rows don't act", () => {
    const { rerender } = render(
      <DataTable aria-label="Keys" data={rows} columns={columns} getRowId={(r) => r.id} activeRowId="b" onRowClick={() => undefined} />,
    );
    expect(row("ci-runner")).toHaveAttribute("aria-current", "true");
    expect(row("ci-runner")).toHaveClass("bg-fill-2");
    expect(screen.getByRole("grid", { name: "Keys" })).not.toHaveAttribute("aria-multiselectable");
    expect(row("ci-runner")).not.toHaveAttribute("aria-selected");
    rerender(<DataTable aria-label="Keys" data={rows} columns={columns} getRowId={(r) => r.id} />);
    expect(screen.getByRole("table", { name: "Keys" })).toBeInTheDocument();
    expect(within(screen.getByRole("table", { name: "Keys" })).getAllByRole("cell").length).toBeGreaterThan(0);
    expect(row("ci-runner")).not.toHaveAttribute("tabindex");
  });

  it("leaves a row closed when the click ends selecting its text, and opens it on a plain click", () => {
    const onRowClick = vi.fn();
    render(<DataTable aria-label="Keys" data={rows} columns={columns} getRowId={(r) => r.id} onRowClick={onRowClick} />);
    window.getSelection()?.selectAllChildren(screen.getByText("ci-runner"));
    fireEvent.click(screen.getByText("ci-runner"));
    expect(window.getSelection()?.toString()).toBe("ci-runner");
    expect(onRowClick).not.toHaveBeenCalled();
    window.getSelection()?.removeAllRanges();
    fireEvent.click(screen.getByText("ci-runner"));
    expect(onRowClick).toHaveBeenCalledWith(rows[1]);
  });

  it("leaves a row that can't be opened plain, for the pointer and the keyboard", () => {
    const onRowClick = vi.fn();
    render(<DataTable aria-label="Keys" data={rows} columns={columns} getRowId={(r) => r.id} onRowClick={onRowClick} rowOpens={(r) => r !== rows[1]} />);
    const [opens, plain] = screen.getAllByRole("row").slice(1);
    expect(opens).toHaveClass("cursor-pointer");
    expect(plain).not.toHaveClass("cursor-pointer");
    fireEvent.click(screen.getByText("ci-runner"));
    fireEvent.keyDown(plain as HTMLElement, { key: "Enter" });
    expect(onRowClick).not.toHaveBeenCalled();
    fireEvent.keyDown(opens as HTMLElement, { key: "Enter" });
    expect(onRowClick).toHaveBeenCalledOnce();
  });

  it("hovers a step past the selected fill on the panel and in a card", () => {
    const { rerender } = render(<DataTable aria-label="Keys" data={rows} columns={columns} getRowId={(r) => r.id} selectable selection={{ b: true }} />);
    expect(row("ci-runner")).toHaveClass("bg-fill-2", "hover:bg-fill-3");
    expect(row("staging")).toHaveClass("hover:bg-fill-1");
    rerender(
      <InsetContent>
        <DataTable aria-label="Keys" data={rows} columns={columns} getRowId={(r) => r.id} selectable selection={{ b: true }} />
      </InsetContent>,
    );
    expect(row("ci-runner")).toHaveClass("bg-raised-pressed", "hover:raised-selected-hover");
    expect(row("staging")).toHaveClass("hover:bg-raised-hover");
  });

  it("changes a column's width from its header's context menu, without dragging", async () => {
    const user = userEvent.setup();
    render(<DataTable aria-label="Keys" data={rows} columns={columns} getRowId={(r) => r.id} />);
    const handle = () => screen.getAllByRole("separator", { name: "Resize column" })[1]!;
    expect(handle()).toHaveAttribute("aria-valuenow", "160");
    await user.pointer({ keys: "[MouseRight]", target: screen.getByRole("button", { name: "Key" }) });
    await user.click(await screen.findByRole("menuitem", { name: "Widen column" }));
    expect(handle()).toHaveAttribute("aria-valuenow", "192");
    await user.pointer({ keys: "[MouseRight]", target: screen.getByRole("button", { name: "Key" }) });
    await user.click(await screen.findByRole("menuitem", { name: "Narrow column" }));
    await user.pointer({ keys: "[MouseRight]", target: screen.getByRole("button", { name: "Key" }) });
    await user.click(await screen.findByRole("menuitem", { name: "Narrow column" }));
    expect(handle()).toHaveAttribute("aria-valuenow", "128");
    await user.pointer({ keys: "[MouseRight]", target: screen.getByRole("button", { name: "Key" }) });
    await user.click(await screen.findByRole("menuitem", { name: "Reset width" }));
    expect(handle()).toHaveAttribute("aria-valuenow", "160");
  });

  it("stays one tab stop with a right-click menu on rows that hold no controls, and opens the menu on the focused row", async () => {
    const user = userEvent.setup();
    render(
      <>
        <DataTable
          aria-label="Keys"
          data={rows}
          columns={columns.filter((c) => c.id !== "open")}
          getRowId={(r) => r.id}
          onRowClick={() => undefined}
          rowMenu={(r) => <Menu.Item>Copy id of {r.key}</Menu.Item>}
        />
        <button type="button">After</button>
      </>,
    );
    const table = screen.getByRole("grid", { name: "Keys" });
    await user.tab();
    expect(row("checkout-web")).toHaveFocus();
    await user.tab();
    expect(screen.getByRole("button", { name: "After" })).toHaveFocus();
    const result = await axe.run(table, { runOnly: { type: "rule", values: ["aria-required-children"] } });
    expect(result.violations).toEqual([]);
    fireEvent.keyDown(row("checkout-web"), { key: "ArrowDown" });
    expect(row("ci-runner")).toHaveFocus();
    fireEvent.contextMenu(row("ci-runner"));
    expect(await screen.findByRole("menuitem", { name: "Copy id of ci-runner" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
    expect(row("ci-runner")).toHaveFocus();
  });

  it("says how to recover when loading failed and there is no retry", () => {
    render(<DataTable aria-label="Keys" data={[]} columns={columns} error="503" />);
    expect(screen.getByRole("alert")).toHaveTextContent("Reload the page to try again.");
  });
});

describe("DataTable ranges and pages", () => {
  const selected = () => screen.getAllByRole("row", { selected: true }).map((r) => within(r).getAllByRole("gridcell")[2]?.textContent);
  const table = () => <DataTable aria-label="Keys" data={rows} columns={columns} getRowId={(r) => r.id} selectable onRowClick={() => undefined} />;

  it("uses the current row index when an existing object moves in a table without row IDs", async () => {
    const user = userEvent.setup();
    const changed = vi.fn();
    const view = (data: Row[]) => <DataTable aria-label="Keys" data={data} columns={columns} selectable onSelectionChange={changed} />;
    const { rerender } = render(view(rows));
    rerender(view(rows.slice(1)));
    await user.click(screen.getByRole("checkbox", { name: "Select ci-runner" }));
    expect(changed).toHaveBeenLastCalledWith({ 0: true });
    expect(selected()).toEqual(["ci-runner"]);
  });

  it("updates the checkbox when the same row becomes unavailable and then available again", async () => {
    const user = userEvent.setup();
    const view = (blocked: boolean) => (
      <DataTable aria-label="Keys" data={rows} columns={columns} getRowId={(r) => r.id} selectable canSelectRow={(r) => !blocked || r.id !== "b"} />
    );
    const { rerender } = render(view(false));
    const box = () => screen.getByRole("checkbox", { name: "Select ci-runner" });
    rerender(view(true));
    expect(box()).toHaveAttribute("aria-disabled", "true");
    act(() => row("ci-runner").focus());
    await user.keyboard(" ");
    expect(screen.queryAllByRole("row", { selected: true })).toHaveLength(0);
    rerender(view(false));
    expect(row("ci-runner")).toHaveFocus();
    await user.click(box());
    expect(selected()).toEqual(["ci-runner"]);
  });

  it("starts a fresh range after the application clears a controlled selection", async () => {
    const user = userEvent.setup();
    const changed = vi.fn();
    const view = (selection: Record<string, boolean>) => (
      <DataTable aria-label="Keys" data={rows} columns={columns} getRowId={(r) => r.id} selectable selection={selection} onSelectionChange={changed} />
    );
    const { rerender } = render(view({}));
    row("checkout-web").focus();
    await user.keyboard("{Shift>}{ArrowDown}{/Shift}");
    expect(changed).toHaveBeenLastCalledWith({ a: true, b: true });
    rerender(view({ a: true, b: true }));
    await user.keyboard("{Shift>}{ArrowUp}{/Shift}");
    expect(changed).toHaveBeenLastCalledWith({ a: true });
    rerender(view({ a: true }));
    await user.keyboard("{Shift>}{ArrowDown}{/Shift}");
    rerender(view({ a: true, b: true }));
    rerender(view({}));
    expect(row("ci-runner")).toHaveFocus();
    await user.keyboard("{Shift>}{ArrowDown}{/Shift}");
    expect(changed).toHaveBeenLastCalledWith({ b: true, c: true });
  });

  it("shrinks a range when Shift and an arrow turn back toward where it began", async () => {
    const user = userEvent.setup();
    render(table());
    row("checkout-web").focus();
    await user.keyboard("{Shift>}{ArrowDown}{ArrowDown}{/Shift}");
    expect(selected()).toEqual(["checkout-web", "ci-runner", "staging"]);
    await user.keyboard("{Shift>}{ArrowUp}{/Shift}");
    expect(selected()).toEqual(["checkout-web", "ci-runner"]);
    await user.keyboard("{Shift>}{ArrowUp}{/Shift}");
    expect(selected()).toEqual(["checkout-web"]);
  });

  it("starts a new range at the row last clicked, keeping the rows already selected", async () => {
    const user = userEvent.setup();
    render(table());
    row("checkout-web").focus();
    await user.keyboard("{Shift>}{ArrowDown}{/Shift}");
    expect(selected()).toEqual(["checkout-web", "ci-runner"]);
    await user.click(screen.getByText("staging"));
    await user.keyboard("{Shift>}{ArrowUp}{/Shift}");
    expect(selected()).toEqual(["checkout-web", "ci-runner", "staging"]);
  });

  it("starts a new range at the row last toggled with Space", async () => {
    const user = userEvent.setup();
    render(table());
    row("checkout-web").focus();
    await user.keyboard("{Shift>}{ArrowDown}{/Shift}");
    await user.keyboard(" ");
    expect(selected()).toEqual(["checkout-web"]);
    await user.keyboard("{Shift>}{ArrowUp}{/Shift}");
    expect(selected()).toEqual(["checkout-web", "ci-runner"]);
  });

  it("starts a new range after the rows are sorted", async () => {
    const user = userEvent.setup();
    render(table());
    row("checkout-web").focus();
    await user.keyboard("{Shift>}{ArrowDown}{/Shift}");
    fireEvent.click(screen.getByRole("button", { name: "Cost" }));
    expect(
      screen
        .getAllByRole("row")
        .slice(1)
        .map((r) => within(r).getAllByRole("gridcell")[2]?.textContent),
    ).toEqual(["ci-runner", "checkout-web", "staging"]);
    row("staging").focus();
    await user.keyboard("{Shift>}{ArrowUp}{/Shift}");
    expect(selected()).toEqual(["ci-runner", "checkout-web", "staging"]);
  });

  it("pages up to the first row, not into the header; only the up arrow climbs there", async () => {
    const user = userEvent.setup();
    const height = vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(400);
    try {
      render(table());
      row("staging").focus();
      await user.keyboard("{PageUp}");
      expect(row("checkout-web")).toHaveFocus();
      await user.keyboard("{PageUp}");
      expect(row("checkout-web")).toHaveFocus();
      await user.keyboard("{PageDown}");
      expect(row("staging")).toHaveFocus();
      await user.keyboard("{Shift>}{PageUp}{/Shift}");
      expect(row("checkout-web")).toHaveFocus();
      expect(selected()).toEqual(["checkout-web", "ci-runner", "staging"]);
      await user.keyboard("{ArrowUp}");
      expect(screen.getByRole("checkbox", { name: "Select all rows" })).toHaveFocus();
    } finally {
      height.mockRestore();
    }
  });
});
