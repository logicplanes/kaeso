import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { LimitPreview } from "~/api/generated/types";
import { LimitPreviewLine } from "./limit-preview";

const preview = (used: string, amount: string, currency: string | null = null): LimitPreview => ({
  used,
  amount,
  currency,
  window_start: null,
  resets_at: null,
  description: "",
});

describe("LimitPreviewLine", () => {
  it("says what the window used in the limit's own unit and share", () => {
    render(<LimitPreviewLine preview={preview("1200", "5000")} kind="token_budget" measure="output" />);
    expect(screen.getByText("Used so far in this window: 1,200 output tokens, 24% of this amount.")).toBeInTheDocument();
  });

  it("calls a sliver of the amount under 1% rather than 0%", () => {
    render(<LimitPreviewLine preview={preview("0.00477", "200", "USD")} kind="spend_budget" measure="all" />);
    expect(screen.getByText("Used so far in this window: $0.00477, under 1% of this amount.")).toBeInTheDocument();
  });

  it("counts requests, says when nothing was used, and shows nothing without an answer", () => {
    const { rerender, container } = render(<LimitPreviewLine preview={preview("1", "4")} kind="request_budget" measure="all" />);
    expect(screen.getByText("Used so far in this window: 1 request, 25% of this amount.")).toBeInTheDocument();
    rerender(<LimitPreviewLine preview={preview("0", "4")} kind="request_budget" measure="all" />);
    expect(screen.getByText("Nothing used so far in this window.")).toBeInTheDocument();
    rerender(<LimitPreviewLine preview={preview("2", "0")} kind="request_budget" measure="all" />);
    expect(screen.getByText("Used so far in this window: 2 requests, under 1% of this amount.")).toBeInTheDocument();
    rerender(<LimitPreviewLine preview={undefined} kind="request_budget" measure="all" />);
    expect(container).toBeEmptyDOMElement();
  });
});
