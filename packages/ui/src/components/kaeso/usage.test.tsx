import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { LimitMeter, UsageBreakdown } from "./usage.js";

describe("UsageBreakdown", () => {
  it("is ShareBar with its tokens until it leaves", () => {
    const { container, rerender } = render(<UsageBreakdown loading className="mt-20" tokens={{ input: 0 }} />);
    expect(container.firstElementChild).toHaveAttribute("aria-busy", "true");
    expect(container.firstElementChild).toHaveClass("mt-20");
    rerender(<UsageBreakdown tokens={{ input: 8 }} />);
    expect(screen.getByRole("img", { name: "Tokens: Input 8 (100%)" })).toBeInTheDocument();
  });
});

describe("LimitMeter", () => {
  it("shows a hard limit with its window and reset", () => {
    const { container } = render(
      <LimitMeter kind="spend" scope="Production" window="per month" used={400} limit={500} valueLabel="$400.00 of $500.00" resets="Resets 1 Nov" />,
    );
    expect(screen.getByRole("meter", { name: "Production, spend limit" })).toHaveAttribute("aria-valuenow", "80");
    expect(screen.getByText("Hard")).toHaveAccessibleDescription("Refuses requests once it is used up.");
    expect(container).not.toHaveTextContent("Limit reached");
    expect(container).toHaveTextContent("$400.00 of $500.00 · per monthResets 1 Nov");
  });

  it("shows a soft limit, and a zero limit as empty", () => {
    render(<LimitMeter kind="tokens" scope="Docs search" window="per day" used={10} limit={0} valueLabel="10 tokens" hard={false} />);
    expect(screen.getByText("Soft")).toHaveAccessibleDescription("Alerts only; requests continue past it.");
    expect(screen.getByRole("meter", { name: "Docs search, tokens limit" })).toHaveAttribute("aria-valuenow", "0");
    render(<LimitMeter kind="requests" scope={<b>All</b>} window="per minute" used={1} limit={10} valueLabel="1" />);
    expect(screen.getByRole("meter", { name: "requests limit" })).toBeInTheDocument();
  });

  it("says that the limit is reached and what happens to requests, on a line of its own over the figure", () => {
    const limit = (used: number, hard = true) => (
      <LimitMeter kind="spend" scope="Checkout" window="Per month" used={used} limit={500} valueLabel="$500.00 of $500.00" hard={hard} />
    );
    const { rerender } = render(limit(499));
    expect(screen.queryByText(/Limit reached/)).not.toBeInTheDocument();
    rerender(limit(500));
    expect(screen.getByText("Limit reached, requests refused")).toHaveClass("block", "text-danger-text");
    expect(screen.getByRole("meter").querySelector(".data-mark")).toHaveClass("bg-danger");
    rerender(limit(1200, false));
    expect(screen.getByText("Limit reached, alerts only")).toHaveClass("text-warning-text");
    expect(screen.getByRole("meter").querySelector(".data-mark"), "the bar has the colour of its sentence").toHaveClass("bg-viz-2");
  });
  it("puts the figure first once it matters, and keeps the rest grey", () => {
    const { rerender } = render(
      <LimitMeter kind="spend" scope="Checkout" window="Per month" used={300} limit={500} valueLabel="$300.00" resets="Resets 1 Nov" />,
    );
    expect(screen.getByText("$300.00")).not.toHaveClass("text-fg");
    rerender(<LimitMeter kind="spend" scope="Checkout" window="Per month" used={450} limit={500} valueLabel="$450.00" resets="Resets 1 Nov" />);
    expect(screen.getByText("$450.00")).toHaveClass("text-fg");
    expect(screen.getByText("Resets 1 Nov").closest(".text-fg-secondary")).toBeInTheDocument();
  });
});
