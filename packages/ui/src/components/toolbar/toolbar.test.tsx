import { afterEach, describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Toolbar } from "@logicplanes/taso/toolbar";
import { FilterChip } from "../filter-chip/filter-chip.js";

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("Toolbar keyboard", () => {
  const bar = (
    <>
      <button type="button">Before</button>
      <Toolbar aria-label="Filters">
        <FilterChip property="Status" operator="is" value="2xx" onRemove={() => undefined} />
        <button type="button">Add filter</button>
        <button type="button" disabled>
          Export
        </button>
        <button type="button">Display options</button>
      </Toolbar>
      <button type="button">After</button>
    </>
  );

  it("is one tab stop, and Tab comes back to the control that last had focus", async () => {
    render(bar);
    screen.getByRole("button", { name: "Before" }).focus();
    await userEvent.tab();
    expect(screen.getByRole("button", { name: /Remove/ })).toHaveFocus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("button", { name: "Add filter" })).toHaveFocus();
    await userEvent.tab();
    expect(screen.getByRole("button", { name: "After" })).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(screen.getByRole("button", { name: "Add filter" })).toHaveFocus();
  });

  it("walks past a chip's static parts and disabled controls, and wraps at the ends", async () => {
    render(bar);
    screen.getByRole("button", { name: /Remove/ }).focus();
    await userEvent.keyboard("{ArrowRight}{ArrowRight}");
    expect(screen.getByRole("button", { name: "Display options" })).toHaveFocus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("button", { name: /Remove/ })).toHaveFocus();
    await userEvent.keyboard("{ArrowLeft}");
    expect(screen.getByRole("button", { name: "Display options" })).toHaveFocus();
  });
});

describe("Toolbar's action", () => {
  it("puts the filters set on a line of their own after its end, inside the same tab stop", async () => {
    render(
      <Toolbar end={<button type="button">Display options</button>} filters={<FilterChip property="Status" operator="is" value="2xx" onRemove={() => {}} />}>
        <button type="button">Add filter</button>
      </Toolbar>,
    );
    const toolbar = screen.getByRole("toolbar", { name: "Filters" });
    expect(within(toolbar).getByRole("group", { name: "Filter: Status" }).parentElement).toHaveClass("w-full");
    await userEvent.tab();
    expect(screen.getByRole("button", { name: "Add filter" })).toHaveFocus();
    await userEvent.keyboard("{ArrowRight}{ArrowRight}");
    expect(screen.getByRole("button", { name: "Remove the Status filter" })).toHaveFocus();
    await userEvent.tab();
    expect(document.body).toHaveFocus();
  });
});
