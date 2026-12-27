import { afterEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import { useRef } from "react";
import { useIndicator } from "./use-indicator.js";

function Choice({ chosen }: { chosen: string }) {
  const track = useRef<HTMLDivElement | null>(null);
  const ind = useIndicator(track, "[data-checked]", chosen);
  return (
    <div ref={track}>
      {["day", "week"].map((v) => (
        <span key={v} {...(v === chosen ? { "data-checked": "" } : {})} />
      ))}
      <output>{!ind.ready ? "hidden" : ind.animate ? "moves" : "stands"}</output>
    </div>
  );
}

function Probe({ layout }: { layout: string }) {
  const track = useRef<HTMLDivElement | null>(null);
  const ind = useIndicator(track, "[data-checked]", layout);
  return (
    <div ref={track} data-testid="track">
      <span data-checked="">Day</span>
      <output>{ind.ready ? "ready" : "waiting"}</output>
    </div>
  );
}

describe("useIndicator", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("measures again once fonts load, but not after the layout it measured for is gone", async () => {
    let loaded: () => void = () => undefined;
    const ready = new Promise<void>((resolve) => (loaded = resolve));
    const fonts = Object.getOwnPropertyDescriptor(document, "fonts");
    Object.defineProperty(document, "fonts", { configurable: true, value: { ready } });
    try {
      const { rerender, unmount } = render(<Probe layout="day" />);
      expect(screen.getByRole("status")).toHaveTextContent("ready");
      const track = screen.getByTestId("track");
      const query = vi.spyOn(track, "querySelector");
      rerender(<Probe layout="week" />);
      unmount();
      const before = query.mock.calls.length;
      await act(async () => {
        loaded();
        await ready;
      });
      expect(query.mock.calls.length).toBe(before);
    } finally {
      if (fonts) Object.defineProperty(document, "fonts", fonts);
      else Reflect.deleteProperty(document, "fonts");
    }
  });

  it("moves from one choice to the next, but appears in its place after none was chosen", async () => {
    const { rerender } = render(<Choice chosen="day" />);
    const mark = screen.getByRole("status");
    await waitFor(() => expect(mark).toHaveTextContent("moves"));
    rerender(<Choice chosen="week" />);
    expect(mark).toHaveTextContent("moves");
    rerender(<Choice chosen="" />);
    expect(mark).toHaveTextContent("hidden");
    rerender(<Choice chosen="day" />);
    expect(mark).toHaveTextContent("stands");
  });
});
