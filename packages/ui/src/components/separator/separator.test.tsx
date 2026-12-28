import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { Separator } from "./separator.js";

describe("Separator", () => {
  it("keeps a label readable to screen readers, beside a separator", () => {
    render(<Separator label="or continue with" />);
    expect(screen.getByText("or continue with")).toHaveClass("text-fg-secondary");
    expect(screen.getAllByRole("separator")).toHaveLength(1);
    expect(screen.getByRole("separator").textContent).toBe("");
  });
  it("keeps a piece of its line on both sides of words that need more than one line", () => {
    const { container } = render(<Separator label="or use the account your administrator created for you" />);
    const lines = container.querySelectorAll(".h-1");
    expect(lines).toHaveLength(2);
    for (const line of lines) expect(line).toHaveClass("min-w-20", "flex-1");
    expect(screen.getByText(/^or use the account/)).toHaveClass("min-w-0", "text-center");
  });
  it("reads out a line that parts two things, not a quotation's rule or a list item's mark", () => {
    const { rerender } = render(<Separator orientation="vertical" tone="default" />);
    expect(screen.getByRole("separator")).toHaveAttribute("aria-orientation", "vertical");
    for (const tone of ["ink", "marker"] as const) {
      rerender(<Separator orientation="vertical" tone={tone} />);
      expect(screen.queryByRole("separator")).toBeNull();
    }
    rerender(<Separator tone="ink" aria-hidden={false} />);
    expect(screen.getByRole("separator")).toBeInTheDocument();
  });
  it("draws its line in forced colours", () => {
    render(<Separator orientation="vertical" />);
    expect(screen.getByRole("separator")).toHaveClass("forced-line", "w-1");
  });
  it("draws a strong rule, and a quotation's ink rule 2px wide when vertical", () => {
    const { rerender } = render(<Separator tone="strong" />);
    expect(screen.getByRole("separator")).toHaveClass("bg-line-strong", "h-1");
    rerender(<Separator tone="ink" orientation="vertical" />);
    const rule = screen.getByRole("separator", { hidden: true });
    expect(rule).toHaveClass("bg-fg", "w-2");
    expect(rule).not.toHaveClass("w-1");
    rerender(<Separator tone="ink" />);
    expect(screen.getByRole("separator", { hidden: true })).toHaveClass("bg-fg", "h-1", "w-full");
  });
});
