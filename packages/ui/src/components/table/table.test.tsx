import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { Table } from "./table.js";

describe("Table", () => {
  it("leaves room at the end of a text column for a link's hover bleed, and keeps numbers on the edge", () => {
    render(
      <Table>
        <Table.Head>
          <Table.Row>
            <Table.HeaderCell>Model</Table.HeaderCell>
            <Table.HeaderCell>Notes</Table.HeaderCell>
            <Table.HeaderCell align="end">Requests</Table.HeaderCell>
          </Table.Row>
        </Table.Head>
        <Table.Body>
          <Table.Row>
            <Table.Cell>claude-haiku-5-5</Table.Cell>
            <Table.Cell>
              <a href="/console/models-and-aliases">Aliases</a>
            </Table.Cell>
            <Table.Cell align="end">1,200</Table.Cell>
          </Table.Row>
        </Table.Body>
      </Table>,
    );
    for (const name of ["Model", "Notes"]) expect(screen.getByRole("columnheader", { name })).toHaveClass("first:ps-0", "last:pe-2");
    expect(screen.getByRole("columnheader", { name: "Requests" })).toHaveClass("last:pe-0", "text-end", "rule-b");
    expect(screen.getByRole("cell", { name: "Aliases" })).toHaveClass("last:pe-2");
    expect(screen.getByRole("cell", { name: "1,200" })).toHaveClass("last:pe-0", "tabular");
  });

  it("keeps a header on one line, or lets a long one wrap at the foot of its row", () => {
    render(
      <Table>
        <Table.Head>
          <Table.Row>
            <Table.HeaderCell>Model</Table.HeaderCell>
            <Table.HeaderCell wrap>Through another organization's identity provider</Table.HeaderCell>
          </Table.Row>
        </Table.Head>
      </Table>,
    );
    expect(screen.getByRole("columnheader", { name: "Model" })).toHaveClass("whitespace-nowrap", "h-36");
    const long = screen.getByRole("columnheader", { name: /another organization/ });
    expect(long).not.toHaveClass("whitespace-nowrap");
    expect(long).toHaveClass("py-8", "align-bottom", "h-36");
  });

  it("draws the line under every row on its cells, the last one too: a shadow on a row is lost in Safari", () => {
    render(
      <Table>
        <Table.Body>
          <Table.Row>
            <Table.Cell>checkout-web</Table.Cell>
          </Table.Row>
          <Table.Row>
            <Table.Cell>ci-runner</Table.Cell>
          </Table.Row>
        </Table.Body>
      </Table>,
    );
    for (const cell of screen.getAllByRole("cell")) expect(cell).toHaveClass("hairline-b");
    for (const row of screen.getAllByRole("row")) expect(row).not.toHaveClass("hairline-b");
  });

  it("leaves the room between columns to the table, unless it is asked to be compact", () => {
    const table = (density?: "compact") => (
      <Table density={density}>
        <Table.Head>
          <Table.Row>
            <Table.HeaderCell>Variable</Table.HeaderCell>
          </Table.Row>
        </Table.Head>
        <Table.Body>
          <Table.Row>
            <Table.Cell>KAESO_LISTEN</Table.Cell>
          </Table.Row>
        </Table.Body>
      </Table>
    );
    const { rerender } = render(table());
    for (const cell of [screen.getByRole("columnheader"), screen.getByRole("cell")]) {
      expect(cell).toHaveClass("table-room", "first:ps-0");
      expect(cell).not.toHaveClass("px-8");
    }
    rerender(table("compact"));
    for (const cell of [screen.getByRole("columnheader"), screen.getByRole("cell")]) expect(cell).toHaveClass("px-8", "first:ps-0");
  });

  it("scrolls sideways inside its own box, under an edge fade, when it is wider than its room, and keeps 40px rows", () => {
    render(
      <Table aria-label="Prices">
        <Table.Body>
          <Table.Row>
            <Table.Cell>claude-sonnet-5-6</Table.Cell>
          </Table.Row>
        </Table.Body>
      </Table>,
    );
    const table = screen.getByRole("table", { name: "Prices" });
    expect(table.parentElement).toHaveClass("overflow-x-auto", "scroll-fade-x");
    expect(screen.getAllByRole("rowgroup")[0]).toHaveClass("*:h-40");
  });

  it("takes keyboard focus only when it has columns to scroll to, and then says which table it is", () => {
    const wide = vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(600);
    const table = (label?: string) => (
      <Table aria-label={label}>
        <Table.Body>
          <Table.Row>
            <Table.Cell>claude-sonnet-5-6</Table.Cell>
          </Table.Row>
        </Table.Body>
      </Table>
    );
    const { rerender } = render(table("Prices"));
    expect(screen.getByRole("group", { name: "Prices, scrolls sideways" })).toHaveAttribute("tabindex", "0");
    expect(screen.getByRole("table", { name: "Prices" })).toBeInTheDocument();
    rerender(table());
    expect(screen.getByRole("group", { name: "Table, scrolls sideways" })).toHaveAttribute("tabindex", "0");
    wide.mockRestore();
  });

  it("is no stop for the keyboard while it fits", () => {
    render(<Table aria-label="Prices" />);
    expect(screen.queryByRole("group")).not.toBeInTheDocument();
    expect(screen.getByRole("table").parentElement).not.toHaveAttribute("tabindex");
  });
});
