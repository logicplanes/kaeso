import { describe, expect, it } from "vitest";
import type { PlaygroundModel } from "~/api/queries/playground";
import { playgroundModel } from "~/test/fixtures/project-logs";
import { panelOptions } from "./modes";

const reasoner = (efforts: string[], takes_effort?: boolean): PlaygroundModel => {
  const { takes_effort: _, ...older } = playgroundModel({ reasoning: true, efforts });
  return { ...older, ...(takes_effort === undefined ? {} : { takes_effort }) } as PlaygroundModel;
};

describe("panelOptions", () => {
  it("offers the efforts of the models that take one", () => {
    const offered = (...models: PlaygroundModel[]) => panelOptions(models).reasoning;
    expect(offered(playgroundModel())).toBe(false);
    expect(offered(reasoner(["high", "low"], true))).toEqual(["low", "high"]);
    expect(offered(reasoner([], true))).toBe(true);
    expect(offered(reasoner([], false))).toEqual([]);
    expect(offered(reasoner(["low", "high"], false))).toEqual([]);
    expect(offered(reasoner(["low"], true), reasoner(["max"], false), reasoner([], false))).toEqual(["low"]);
  });

  it("offers an older gateway's models what they list, or every effort", () => {
    expect(panelOptions([reasoner(["low"])]).reasoning).toEqual(["low"]);
    expect(panelOptions([reasoner([])]).reasoning).toBe(true);
  });
});
