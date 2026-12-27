import { describe, expect, it } from "vitest";
import { groupSmall } from "./donut.js";
import { shareLabel, wholeShares } from "./shares.js";
import { VIZ, assignSeries, seriesColors, seriesIndex, tickLabel, tokenKindColor } from "./core.js";
import { swatches } from "@logicplanes/kaeso-tokens";
import { SWATCHES } from "../avatar/swatches.js";
import { nearestSwatches } from "./swatches.js";

describe("series colors", () => {
  it("keeps an entity's slot for the session", () => {
    expect(seriesIndex("model-a")).toBe(seriesIndex("model-a"));
  });
  it("is the same wherever it is computed (server and client)", () => {
    expect([...assignSeries(["a", "b", "c"])]).toEqual([...assignSeries(["a", "b", "c"])]);
  });
  it("never puts near twins in one chart", () => {
    const near: Record<number, number> = { 1: 6, 6: 1, 2: 5, 5: 2, 3: 7, 7: 3 };
    const slots = [...assignSeries(["gpt-5", "gpt-5-mini", "claude-sonnet-4-5", "claude-haiku-4-5"]).values()];
    for (const s of slots) if (near[s] !== undefined) expect(slots).not.toContain(near[s]);
    expect(new Set(slots).size).toBe(slots.length);
  });
  it("never gives a series a colour another series already carries", () => {
    for (const taken of VIZ) {
      const colors = seriesColors(["a", "b", "c", "solo"].slice(0, 3), false, [taken]);
      expect([...colors.values()]).not.toContain(taken);
      expect(seriesColors(["solo"], false, [taken]).get("solo")).not.toBe(taken);
    }
    expect(seriesColors(["solo"]).get("solo")).toBe(VIZ[0]);
  });
  it("names the swatches in the order they are given out, one per token, and finds the ones nearest a picture's colour", () => {
    expect(SWATCHES).toEqual(swatches.map((_, i) => `var(--k-swatch-${i + 1})`));
    expect(nearestSwatches([37, 99, 235])[0]).toBe(0);
    expect(nearestSwatches([234, 88, 12])[0]).toBe(1);
    expect(nearestSwatches([20, 184, 166])[0]).toBe(2);
    expect(nearestSwatches([110, 110, 112])).toEqual([]);
    expect([...nearestSwatches([217, 70, 239])].sort((a, b) => a - b)).toEqual(SWATCHES.map((_, i) => i));
  });
  it("draws cache read as the soft variant of input's blue", () => {
    expect(tokenKindColor("input")).toBe("var(--k-viz-1)");
    expect(tokenKindColor("cacheRead")).toBe("var(--k-viz-1-soft)");
    expect(tokenKindColor("output")).toBe("var(--k-viz-3)");
  });
});

describe("chart helpers", () => {
  it("groups slices under 2% into Other", () => {
    const out = groupSmall([
      { id: "a", label: "A", value: 90 },
      { id: "b", label: "B", value: 8 },
      { id: "c", label: "C", value: 1 },
      { id: "d", label: "D", value: 1 },
    ]);
    expect(out.map((s) => s.id)).toEqual(["a", "b", "__other"]);
    expect(out[2]?.value).toBe(2);
  });
  it("keeps a lone small slice under its own name", () => {
    const out = groupSmall([
      { id: "a", label: "A", value: 96 },
      { id: "b", label: "B", value: 3.6 },
      { id: "c", label: "C", value: 0.4 },
    ]);
    expect(out.map((s) => s.label)).toEqual(["A", "B", "C"]);
  });
  it("reads a share that rounds to nothing as under one percent", () => {
    expect(shareLabel(0.4, 100)).toBe("<1%");
    expect(shareLabel(0, 100)).toBe("0%");
    expect(shareLabel(96, 100)).toBe("96%");
    expect(shareLabel(99.7, 100)).toBe(">99%");
    expect(shareLabel(100, 100)).toBe("100%");
  });
  it("drops zero cents from axis labels", () => {
    const label = tickLabel((v) => `$${v.toFixed(2)}`);
    expect(label(20)).toBe("$20");
    expect(label(2.5)).toBe("$2.50");
  });
});

describe("whole shares", () => {
  it("adds up to 100", () => {
    expect(wholeShares([0.0003, 0.03, 0.06, 0.0000003])).toEqual(["<1%", "33%", "67%", "<1%"]);
    expect(wholeShares([997, 2, 1])).toEqual([">99%", "<1%", "<1%"]);
    expect(wholeShares([5, 0])).toEqual(["100%", "0%"]);
    expect(wholeShares([1, 1, 1])).toEqual(["34%", "33%", "33%"]);
  });
  it("is 0% for nothing", () => {
    expect(wholeShares([0, 0])).toEqual(["0%", "0%"]);
  });
});
