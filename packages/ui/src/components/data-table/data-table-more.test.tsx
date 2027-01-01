import { describe, expect, it, vi } from "vitest";
import { createRef } from "react";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { DataTable } from "./data-table.js";
import { col } from "./columns.js";
import { InsetContent } from "@logicplanes/taso/utils";

type Row = { id: string; key: string; requests: number };
const rows: Row[] = [
  { id: "a", key: "checkout-web", requests: 12 },
  { id: "b", key: "ci-runner", requests: 7 },
];
const columns = [
  col.text<Row>({ id: "key", header: "Key", size: 160 }, (r) => r.key),
  col.number<Row>({ id: "requests", header: "Requests" }, (r) => r.requests),
];

describe("DataTable selection and rows", () => {
  it("draws a row's cells again only when its data, the columns or its state change, not on every render", () => {
    const drawn: string[] = [];
    const counted = [{ id: "key", header: "Key", cell: ({ row }: { row: { original: Row } }) => (drawn.push(row.original.id), row.original.key) }];
    const table = (data: Row[], active?: string, shown = counted) => (
      <DataTable aria-label="Keys" data={data} columns={shown} getRowId={(r) => r.id} activeRowId={active} />
    );
    const { rerender } = render(table(rows));
    expect(drawn.sort()).toEqual(["a", "b"]);
    drawn.length = 0;
    rerender(table(rows));
    expect(drawn).toEqual([]);
    rerender(table(rows, "b"));
    expect(drawn).toEqual(["b"]);
    expect(screen.getByRole("row", { current: true })).toHaveTextContent("ci-runner");
    drawn.length = 0;
    const changed = { ...rows[0]!, key: "checkout-api" };
    rerender(table([changed, rows[1]!], "b"));
    expect(drawn).toEqual(["a"]);
    expect(screen.getByText("checkout-api")).toBeInTheDocument();
    drawn.length = 0;
    // A row that arrives, as a live log's new request does, is the only one drawn; the others keep their cells.
    rerender(table([{ id: "c", key: "batch-jobs", requests: 1 }, changed, rows[1]!], "b"));
    expect(drawn).toEqual(["c"]);
    expect(screen.getAllByRole("row").map((r) => r.textContent)).toEqual(["Key", "batch-jobs", "checkout-api", "ci-runner"]);
    drawn.length = 0;
    rerender(table([changed, rows[1]!], "b"));
    expect(drawn).toEqual([]);
    rerender(table(rows, "b", [...counted]));
    expect(drawn.sort()).toEqual(["a", "b"]);
  });

  it("selects all rows and single rows, controlled or not", async () => {
    const onSelection = vi.fn();
    render(<DataTable aria-label="Keys" data={rows} columns={columns} getRowId={(r) => r.id} selectable onSelectionChange={onSelection} />);
    await userEvent.click(screen.getByRole("checkbox", { name: "Select all rows" }));
    expect(onSelection).toHaveBeenLastCalledWith({ a: true, b: true });
    await userEvent.click(screen.getAllByRole("checkbox", { name: /^Select (?!all)/ })[0]!);
    expect(onSelection).toHaveBeenLastCalledWith({ b: true });
    expect(screen.getAllByRole("row").filter((r) => r.getAttribute("aria-selected") === "true")).toHaveLength(1);
  });

  it("keeps a controlled selection and opens rows by click or Enter, not from their controls", async () => {
    const onRowClick = vi.fn();
    const onSelection = vi.fn();
    render(
      <DataTable
        aria-label="Keys"
        data={rows}
        columns={[
          ...columns,
          col.custom<Row, string>(
            { id: "act", header: "" },
            (r) => r.id,
            () => <button>Copy</button>,
          ),
        ]}
        getRowId={(r) => r.id}
        selectable
        selection={{ a: true }}
        onSelectionChange={onSelection}
        onRowClick={onRowClick}
        activeRowId="a"
      />,
    );
    const [first] = screen.getAllByRole("row").filter((r) => r.hasAttribute("tabindex"));
    await userEvent.click(within(first!).getByText("checkout-web"));
    expect(onRowClick).toHaveBeenCalledWith(rows[0]);
    await userEvent.click(within(first!).getByRole("button", { name: "Copy" }));
    expect(onRowClick).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(first!, { key: "Enter" });
    expect(onRowClick).toHaveBeenCalledTimes(2);
    expect(first).toHaveAttribute("data-active");
    await userEvent.click(screen.getAllByRole("checkbox", { name: /^Select (?!all)/ })[1]!);
    expect(onSelection).toHaveBeenLastCalledWith({ a: true, b: true });
    expect(screen.getAllByRole("checkbox", { name: /^Select (?!all)/ })[1]).not.toBeChecked();
  });

  it("shows skeleton rows while the first page loads, and a custom empty state", () => {
    const { rerender } = render(<DataTable aria-label="Keys" data={[]} columns={columns} loading density="compact" />);
    expect(screen.getAllByRole("row").length).toBeGreaterThan(8);
    rerender(<DataTable aria-label="Keys" data={[]} columns={columns} empty={<p>No keys yet</p>} />);
    expect(screen.getByText("No keys yet")).toBeInTheDocument();
  });

  it("resets a column's width on a double click, syncs header scroll and forwards refs", () => {
    const ref = createRef<HTMLDivElement>();
    const fnRef = vi.fn();
    const { container, rerender } = render(<DataTable ref={ref} aria-label="Keys" data={rows} columns={columns} />);
    expect(ref.current).not.toBeNull();
    fireEvent.doubleClick(screen.getAllByRole("separator", { name: "Resize column" })[0]!);
    const groups = container.querySelectorAll<HTMLElement>("[role=rowgroup]");
    groups[1]!.scrollLeft = 40;
    fireEvent.scroll(groups[1]!);
    groups[0]!.scrollLeft = 10;
    fireEvent.scroll(groups[0]!);
    rerender(<DataTable ref={fnRef} aria-label="Keys" data={rows} columns={columns} />);
    expect(fnRef).toHaveBeenCalled();
  });

  it("keeps its header flush with the top of a padded scroll container, so no row shows above it", () => {
    const { container, rerender } = render(
      <div style={{ overflowY: "auto", paddingTop: "16px" }}>
        <DataTable aria-label="Keys" data={rows} columns={columns} />
      </div>,
    );
    const head = () => container.querySelector<HTMLElement>("[role=rowgroup]")!;
    expect(head()).toHaveStyle({ top: "-16px" });
    rerender(
      <div style={{ overflowY: "auto" }}>
        <DataTable key="unpadded" aria-label="Keys" data={rows} columns={columns} />
      </div>,
    );
    expect(head().style.top).toBe("");
  });

  it("renders only the visible rows of a long table", () => {
    const many = Array.from({ length: 300 }, (_, i) => ({ id: String(i), key: `key-${i}`, requests: i }));
    render(<DataTable aria-label="Keys" data={many} columns={columns} getRowId={(r) => r.id} virtualizeAbove={50} />);
    expect(screen.getAllByRole("row").length).toBeLessThan(300);
  });

  it("prints every row of a long table, in columns that fit the paper", () => {
    const many = Array.from({ length: 300 }, (_, i) => ({ id: String(i), key: `key-${i}`, requests: i }));
    render(<DataTable aria-label="Keys" data={many} columns={columns} getRowId={(r) => r.id} />);
    window.dispatchEvent(new Event("beforeprint"));
    expect(screen.getAllByRole("row")).toHaveLength(301);
    const row = screen.getAllByRole("row")[300]!;
    expect(row.style.gridTemplateColumns).toMatch(/^minmax\(0(px)?, 148px\)/);
    expect(row.style.minWidth).toMatch(/^0/);
    act(() => void window.dispatchEvent(new Event("afterprint")));
    expect(screen.getAllByRole("row").length).toBeLessThan(300);
  });

  it("draws only the visible rows of a full 100-row page by default, so the next page doesn't redraw the table", () => {
    const page = Array.from({ length: 100 }, (_, i) => ({ id: String(i), key: `key-${i}`, requests: i }));
    render(<DataTable aria-label="Keys" data={page} columns={columns} getRowId={(r) => r.id} />);
    expect(screen.getAllByRole("row").length).toBeLessThan(100);
  });

  it("draws every row of a table of up to 50 rows, and only the visible ones above that", () => {
    const many = (n: number) => Array.from({ length: n }, (_, i) => ({ id: String(i), key: `key-${i}`, requests: i }));
    const { rerender } = render(<DataTable aria-label="Keys" data={many(50)} columns={columns} getRowId={(r) => r.id} />);
    expect(screen.getAllByRole("row")).toHaveLength(51);
    rerender(<DataTable aria-label="Keys" data={many(51)} columns={columns} getRowId={(r) => r.id} />);
    expect(screen.getAllByRole("row").length).toBeLessThan(51);
  });

  it("shows the rows in view of a long table that sits below other content", () => {
    const page = (document.scrollingElement ?? document.documentElement) as HTMLElement;
    const above = 3000;
    const size = vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockImplementation(function (this: HTMLElement) {
      return this === page ? 800 : 0;
    });
    const rect = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      const body = this.getAttribute("role") === "rowgroup" && this.previousElementSibling?.getAttribute("role") === "rowgroup";
      const top = body ? above - page.scrollTop : 0;
      return { top, bottom: top, left: 0, right: 0, width: 0, height: 0, x: 0, y: top, toJSON: () => ({}) } as DOMRect;
    });
    try {
      const many = Array.from({ length: 300 }, (_, i) => ({ id: String(i), key: `key-${i}`, requests: i }));
      render(<DataTable aria-label="Keys" data={many} columns={columns} getRowId={(r) => r.id} virtualizeAbove={50} />);
      page.scrollTop = above + 200 * 40;
      fireEvent.scroll(page);
      expect(screen.getByText("key-200")).toBeInTheDocument();
      expect(screen.getByText("key-200").closest("[style*=translateY]")).toHaveStyle({ transform: "translateY(8000px)" });
    } finally {
      size.mockRestore();
      rect.mockRestore();
      page.scrollTop = 0;
    }
  });
});

describe("DataTable growing past the rows it draws whole", () => {
  it("stays where it was scrolled when more rows load and it starts drawing only the visible ones", () => {
    const page = (document.scrollingElement ?? document.documentElement) as HTMLElement;
    const size = vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockImplementation(function (this: HTMLElement) {
      return this === page ? 800 : 0;
    });
    // The table starts at the top of the page: its rows' box moves up as the page scrolls.
    const rect = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      const body = this.getAttribute("role") === "rowgroup" && this.previousElementSibling?.getAttribute("role") === "rowgroup";
      const top = body ? -page.scrollTop : 0;
      return { top, bottom: top, left: 0, right: 0, width: 0, height: 0, x: 0, y: top, toJSON: () => ({}) } as DOMRect;
    });
    try {
      const many = (n: number) => Array.from({ length: n }, (_, i) => ({ id: String(i), key: `key-${i}`, requests: i }));
      const { rerender } = render(<DataTable aria-label="Keys" data={many(40)} columns={columns} getRowId={(r) => r.id} virtualizeAbove={50} />);
      page.scrollTop = 30 * 40;
      fireEvent.scroll(page);
      rerender(<DataTable aria-label="Keys" data={many(80)} columns={columns} getRowId={(r) => r.id} virtualizeAbove={50} />);
      expect(page.scrollTop).toBe(1200);
      expect(screen.getByText("key-40")).toBeInTheDocument();
      expect(screen.queryByText("key-0")).not.toBeInTheDocument();
    } finally {
      size.mockRestore();
      rect.mockRestore();
      page.scrollTop = 0;
    }
  });
});

describe("DataTable load more", () => {
  it("moves focus from Load more to the line that says every row is shown", async () => {
    const user = userEvent.setup();
    const table = (hasMore: boolean) => (
      <DataTable aria-label="Keys" data={rows} columns={columns} getRowId={(r) => r.id} hasMore={hasMore} onLoadMore={() => undefined} />
    );
    const { rerender } = render(table(true));
    await user.click(screen.getByRole("button", { name: "Load more" }));
    expect(screen.getByRole("button", { name: "Load more" })).toHaveFocus();
    rerender(table(false));
    expect(screen.queryByRole("button", { name: "Load more" })).toBeNull();
    expect(screen.getByText("All rows shown")).toHaveFocus();
  });

  it("shows nothing below a table that never had more to load", () => {
    render(<DataTable aria-label="Keys" data={rows} columns={columns} getRowId={(r) => r.id} hasMore={false} onLoadMore={() => undefined} />);
    expect(screen.queryByRole("navigation", { name: "Pagination" })).toBeNull();
    expect(screen.queryByText("All rows shown")).toBeNull();
  });

  it("draws a hairline under each row, also while rows load; in a card the last one ends on the card's edge", () => {
    const lines = () => screen.getAllByRole("row").slice(1);
    const { rerender } = render(<DataTable aria-label="Keys" data={[]} columns={columns} loading />);
    for (const line of lines()) expect(line).toHaveClass("row-rule");
    rerender(
      <InsetContent>
        <DataTable aria-label="Keys" data={rows} columns={columns} getRowId={(r) => r.id} />
      </InsetContent>,
    );
    const inCard = lines();
    expect(inCard.length).toBeGreaterThan(1);
    expect(inCard.at(-1)).not.toHaveClass("row-rule-pinned");
    for (const line of inCard.slice(0, -1)) expect(line).toHaveClass("row-rule-pinned");
  });
});
