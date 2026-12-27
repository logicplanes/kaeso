import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { FilterRow } from "./filter-row.js";
import { Button } from "../button/button.js";

describe("FilterRow", () => {
  it("is a Toolbar with its tabs, its filters under their name and its action", () => {
    const { rerender } = render(
      <FilterRow data-testid="row" tabs={<span>Tabs</span>} filtersLabel="Filter the audit log" action={<Button>Invite members</Button>}>
        <Button>Every role</Button>
      </FilterRow>,
    );
    const toolbar = screen.getByRole("toolbar", { name: "Filter the audit log" });
    expect(toolbar).toContainElement(screen.getByRole("button", { name: "Every role" }));
    expect(toolbar).not.toContainElement(screen.getByRole("button", { name: "Invite members" }));
    expect(screen.getByTestId("row")).toHaveTextContent("TabsEvery roleInvite members");
    rerender(<FilterRow tabs={<span>Tabs</span>}>filters</FilterRow>);
    expect(screen.getByRole("toolbar", { name: "Filters" })).toHaveTextContent("filters");
  });
});
