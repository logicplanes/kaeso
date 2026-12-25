import { afterEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { useRef } from "react";
import { useTruncated } from "./use-truncated.js";

function Label({ enabled = true }: { enabled?: boolean | undefined }) {
  const ref = useRef<HTMLSpanElement | null>(null);
  const cut = useTruncated(ref, enabled);
  return (
    <span ref={ref} data-testid="label">
      {cut ? "cut" : "whole"}
    </span>
  );
}

describe("useTruncated", () => {
  afterEach(() => vi.restoreAllMocks());

  it("measures before the first paint, and again once it is turned back on", () => {
    const reads = vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(240);
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(120);
    const { rerender } = render(<Label />);
    expect(screen.getByTestId("label")).toHaveTextContent("cut");
    rerender(<Label enabled={false} />);
    reads.mockClear();
    rerender(<Label enabled />);
    expect(reads).toHaveBeenCalled();
  });
});
