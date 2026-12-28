import { afterEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { useRef } from "react";
import { isCut, useTruncated } from "./use-truncated.js";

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

function box(size: { scrollWidth: number; scrollHeight: number }, whiteSpace: string): HTMLElement {
  const el = document.createElement("span");
  el.style.whiteSpace = whiteSpace;
  for (const [key, value] of Object.entries({ clientWidth: 214, clientHeight: 20, ...size })) Object.defineProperty(el, key, { value });
  document.body.append(el);
  return el;
}

describe("isCut", () => {
  it("finds a line cut at its end, and lines that go on below", () => {
    expect(isCut(box({ scrollWidth: 451, scrollHeight: 20 }, "nowrap"))).toBe(true);
    expect(isCut(box({ scrollWidth: 214, scrollHeight: 60 }, "normal"))).toBe(true);
    expect(isCut(box({ scrollWidth: 214, scrollHeight: 20 }, "normal"))).toBe(false);
  });

  it("doesn't take the room a finger gets around a link for text that is cut", () => {
    expect(isCut(box({ scrollWidth: 214, scrollHeight: 26 }, "nowrap"))).toBe(false);
  });
});
