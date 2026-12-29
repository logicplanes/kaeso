import { afterEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { TilesHead } from "./head";

afterEach(() => vi.restoreAllMocks());

describe("TilesHead", () => {
  it("says the longest wording that has room, and the shortest where none has", () => {
    let width = 900;
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockImplementation(() => width);
    const line = ["Research agent +$13.36, Checkout assistant +$11.88", "Research agent +$13.36"];
    const { unmount } = render(<TilesHead figure="$170.94" says="16% more than 5 weeks earlier" detail={line} />);
    expect(screen.getByText(line[0]!)).toBeInTheDocument();
    unmount();
    width = 200;
    const second = render(<TilesHead figure="$170.94" says="16% more than 5 weeks earlier" detail={line} />);
    expect(screen.getByText(line[1]!)).toBeInTheDocument();
    second.unmount();
    width = 20;
    render(<TilesHead figure="$170.94" says="16% more" detail={line} controls={<button type="button">Cost</button>} />);
    expect(screen.getByText(line[1]!)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cost" })).toBeInTheDocument();
  });
});
