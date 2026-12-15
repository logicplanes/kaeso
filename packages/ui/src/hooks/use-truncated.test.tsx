import { afterEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { Activity, useRef } from "react";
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

function Page({ shown, enabled }: { shown: boolean; enabled?: boolean | undefined }) {
  return (
    <Activity mode={shown ? "visible" : "hidden"}>
      <Label enabled={enabled} />
    </Activity>
  );
}

describe("useTruncated", () => {
  afterEach(() => vi.restoreAllMocks());

  it("measures before the first paint, and again once it is turned back on", () => {
    const reads = vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(240);
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(120);
    const { rerender } = render(<Page shown />);
    expect(screen.getByTestId("label")).toHaveTextContent("cut");
    rerender(<Page shown enabled={false} />);
    reads.mockClear();
    rerender(<Page shown enabled />);
    expect(reads).toHaveBeenCalled();
  });

  it("keeps what it measured when a page hidden by Activity is shown again, without laying the page out", () => {
    const reads = vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(240);
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(120);
    const { rerender } = render(<Page shown />);
    act(() => rerender(<Page shown={false} />));
    reads.mockClear();
    act(() => rerender(<Page shown />));
    expect(reads).not.toHaveBeenCalled();
    expect(screen.getByTestId("label")).toHaveTextContent("cut");
  });
});
