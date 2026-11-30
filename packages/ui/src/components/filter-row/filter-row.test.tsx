import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { FilterRow } from "./filter-row.js";
import { Tabs } from "../tabs/tabs.js";
import { Button } from "../button/button.js";
import { InsetContent } from "../../utils/inset.js";

function Row() {
  return (
    <FilterRow
      data-testid="row"
      tabs={
        <Tabs variant="pill" defaultValue="all">
          <Tabs.List aria-label="State">
            <Tabs.Tab value="all">All</Tabs.Tab>
            <Tabs.Tab value="active">Active</Tabs.Tab>
            <Tabs.Tab value="suspended">Suspended</Tabs.Tab>
          </Tabs.List>
        </Tabs>
      }
    >
      <Button size="sm">Every preset</Button>
      <Button size="sm">Every project</Button>
    </FilterRow>
  );
}

describe("FilterRow", () => {
  it("puts the tabs first and the filters in their own toolbar", () => {
    render(<Row />);
    const toolbar = screen.getByRole("toolbar", { name: "Filters" });
    expect(toolbar).toContainElement(screen.getByRole("button", { name: "Every preset" }));
    expect(toolbar).not.toContainElement(screen.getByRole("tablist"));
    expect(screen.getByRole("tablist").compareDocumentPosition(toolbar) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
  it("on a phone, gives the filters the whole line under the tabs, so a search can fill what the other filters leave", () => {
    render(<Row />);
    expect(screen.getByRole("toolbar", { name: "Filters" })).toHaveClass("max-sm:w-full", "max-w-full");
  });
  it("moves across the filters with Left and Right, and leaves the tabs' arrows to the tabs", async () => {
    render(<Row />);
    screen.getByRole("button", { name: "Every preset" }).focus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("button", { name: "Every project" })).toHaveFocus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("button", { name: "Every preset" })).toHaveFocus();
    screen.getByRole("tab", { name: "All" }).focus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("tab", { name: "Active" })).toHaveFocus();
  });
  it("takes the settings rhythm in a padded column", () => {
    const { rerender } = render(<Row />);
    expect(screen.getByTestId("row")).toHaveClass("px-gutter");
    rerender(
      <InsetContent>
        <Row />
      </InsetContent>,
    );
    expect(screen.getByTestId("row")).toHaveClass("pt-16", "pb-16");
    expect(screen.getByTestId("row")).not.toHaveClass("px-gutter");
  });
  it("has no toolbar without filters", () => {
    render(<FilterRow tabs={<span>Tabs</span>} />);
    expect(screen.queryByRole("toolbar")).not.toBeInTheDocument();
  });
});
