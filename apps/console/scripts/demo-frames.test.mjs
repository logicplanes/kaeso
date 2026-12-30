import { describe, expect, it } from "vitest";
import { pictures, shownAt, way } from "./demo-frames.mjs";

describe("the README recording's frames", () => {
  it("leaves waits out and shows what was slowed at its real speed", () => {
    const paces = [
      { at: 100, slowness: Infinity },
      { at: 110, slowness: 4 },
      { at: 118, slowness: Infinity },
      { at: 200, slowness: 1 },
    ];
    expect([50, 105, 110, 114, 118, 150, 200, 203].map((time) => shownAt(time, paces))).toEqual([0, 0, 0, 1, 2, 2, 2, 5]);
  });

  it("shows in each picture the last frame that had come by its end, and holds the last one", () => {
    const frames = [
      { file: "0.jpg", time: 0 },
      { file: "1.jpg", time: 0.12 },
      { file: "2.jpg", time: 0.18 },
      { file: "3.jpg", time: 0.4 },
    ];
    expect(pictures(frames, 0.6, 100)).toEqual(["0.jpg", "2.jpg", "2.jpg", "2.jpg", "3.jpg", "3.jpg"]);
  });

  it("shows nothing of what was left out: at a cut the last frame counts", () => {
    const frames = [
      { file: "before.jpg", time: 0 },
      { file: "loading.jpg", time: 0.2 },
      { file: "ready.jpg", time: 0.2 },
    ];
    expect(pictures(frames, 0.4, 100)).toEqual(["before.jpg", "before.jpg", "ready.jpg", "ready.jpg"]);
  });

  it("refuses a recording without frames", () => {
    expect(() => pictures([], 1, 30)).toThrow("demo: the screencast sent no frames");
  });
});

describe("the README recording's pointer", () => {
  const far = way({ x: 1100, y: 20 }, { x: 20, y: 800 }, 30);
  const step = (points, i) => Math.hypot(points[i].x - points[i - 1].x, points[i].y - points[i - 1].y);

  it("ends where it is sent", () => {
    expect(far.at(-1)).toEqual({ x: expect.closeTo(20), y: expect.closeTo(800) });
  });

  it("speeds up and slows down, and never jumps, also across the whole window", () => {
    const steps = far.slice(1).map((_, i) => step(far, i + 1));
    expect(Math.max(...steps)).toBeLessThan(90);
    expect(steps[0]).toBeLessThan(Math.max(...steps) / 3);
    expect(steps.at(-1)).toBeLessThan(Math.max(...steps) / 3);
  });

  it("bends a little to the side of the straight way", () => {
    const flat = way({ x: 0, y: 500 }, { x: 1000, y: 500 }, 30);
    const highest = Math.min(...flat.map((point) => point.y));
    expect(highest).toBeGreaterThan(440);
    expect(highest).toBeLessThan(470);
  });
});
