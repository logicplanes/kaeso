import { describe, expect, it } from "vitest";
import { fromRoute } from "./draft";
import { parseLabels, parseRoute, passed, pathIds, toneOf } from "./send";
import { labelled } from "./test-panel";
import { modelRoute } from "~/test/fixtures/project";

describe("parseRoute", () => {
  it("reads every step of the header, with its model, status and time", () => {
    expect(
      parseRoute(
        '"route";skipped, "route.fallback";model="anthropic/claude-sonnet-4-5";status=529;dur=1204, "route.fallback.fallback";model="custom/a \\"quoted\\" \\\\ model";status=200',
      ),
    ).toEqual([
      { path: "route", model: null, status: null, ms: null },
      { path: "route.fallback", model: "anthropic/claude-sonnet-4-5", status: 529, ms: 1204 },
      { path: "route.fallback.fallback", model: 'custom/a "quoted" \\ model', status: 200, ms: null },
    ]);
  });

  it("leaves out what a best step chose and keeps the models it tried", () => {
    expect(
      parseRoute(
        '"route";by=throughput;branch=1;explored;b0=42.500;b1=0.007, "route.branches.1.step";model="openai/gpt-5";status=503;dur=12, "route.branches.0.step";model="anthropic/claude-sonnet-4-5";status=200',
      ),
    ).toEqual([
      { path: "route.branches.1.step", model: "openai/gpt-5", status: 503, ms: 12 },
      { path: "route.branches.0.step", model: "anthropic/claude-sonnet-4-5", status: 200, ms: null },
    ]);
    const root = fromRoute({
      type: "best",
      by: "latency",
      branches: [{ step: modelRoute("cm_sonnet") }, { step: modelRoute("cm_haiku") }],
      fallback: modelRoute("cm_sonnet"),
      fall_back_on: ["unavailable"],
    });
    const steps = passed(root, parseRoute('"route";by=latency;branch=1;b1=300, "route.branches.1.step";status=503, "route.fallback";status=200'));
    expect(steps.map((p) => (p.kind === "decision" ? p.taken : p.path))).toEqual(["branches.1.step", "route.branches.1.step", "route.fallback"]);
  });

  it("is empty without the header and stops at what it can't read", () => {
    expect(parseRoute(null)).toEqual([]);
    expect(parseRoute("")).toEqual([]);
    const ok = { path: "route", model: null, status: 200, ms: null };
    expect(parseRoute('"route";note="kept";;status=200;weight=?1, nonsense')).toEqual([ok]);
    expect(parseRoute('"route";status=200, "route.then')).toEqual([ok]);
    expect(parseRoute('"route";status=200, "route.then\\')).toEqual([ok]);
  });
});

describe("passed", () => {
  const root = fromRoute({
    type: "condition",
    match: "all",
    rules: [{ field: "header", name: "x-plan", op: "equals", value: "paid" }],
    then: {
      type: "split",
      by: "request",
      header: null,
      branches: [
        { weight: 30, step: modelRoute("cm_sonnet") },
        { weight: 70, step: modelRoute("cm_haiku", modelRoute("cm_sonnet")) },
      ],
    },
    else: modelRoute("cm_haiku"),
  });

  it("lists each decision once, before the models it leads to", () => {
    const steps = passed(root, [
      { path: "route.then.branches.1.step", model: "anthropic/claude-haiku-4-5", status: 503, ms: 20 },
      { path: "route.then.branches.1.step.fallback", model: "anthropic/claude-sonnet-4-5", status: 200, ms: null },
      { path: "route.gone", model: null, status: null, ms: null },
    ]);
    expect(steps.map((p) => [p.kind, p.path, p.kind === "decision" ? p.taken : p.last])).toEqual([
      ["decision", "route", "then.branches.1.step"],
      ["decision", "route.then", "branches.1.step"],
      ["tried", "route.then.branches.1.step", false],
      ["tried", "route.then.branches.1.step.fallback", false],
    ]);
    expect(pathIds(root, [{ path: "route.else", model: null, status: 200, ms: null }])).toHaveLength(2);
  });

  it("tones a status by its class", () => {
    expect([toneOf(200), toneOf(429), toneOf(529), toneOf(0)]).toEqual(["success", "warning", "danger", "danger"]);
  });
});

describe("classify steps in the route header", () => {
  const header =
    '"route";classify;model="openai/gpt-6-luna";label="complex";p=91;dur=212, "route.branches.1.step";classify;model="openai/gpt-6-luna";label="else";else="timeout";dur=1500, "route.branches.1.step.else";model="anthropic/claude-sonnet-4-5";status=200';

  it("reads each label apart from the models a request tried", () => {
    expect(parseRoute(header)).toEqual([{ path: "route.branches.1.step.else", model: "anthropic/claude-sonnet-4-5", status: 200, ms: null }]);
    expect(parseLabels(header)).toEqual([
      { path: "route", model: "openai/gpt-6-luna", label: "complex", percent: 91, cached: false, why: null, ms: 212 },
      { path: "route.branches.1.step", model: "openai/gpt-6-luna", label: "else", percent: null, cached: false, why: "timeout", ms: 1500 },
    ]);
    expect(parseLabels('"route";classify;model="openai/gpt-6-luna";label="simple";p=70;cached')[0]).toMatchObject({ cached: true, percent: 70 });
    expect(parseLabels('"route";classify;label="else";else="something-new"')[0]).toMatchObject({ label: "else", why: null, model: null });
    expect(parseLabels('"route";classify;else="timeout"')[0]).toMatchObject({ label: "else", why: "timeout" });
    expect(parseLabels(null)).toEqual([]);
  });

  it("says which label took a request down its branch, and why one took Else", () => {
    const [complex, timeout] = parseLabels(header);
    expect(labelled(complex)).toBe("Labelled complex, 91% sure, in 212 ms");
    expect(labelled(timeout)).toBe("Takes Else: No label in time");
    expect(labelled({ path: "route", model: null, label: "simple", percent: 70, cached: true, why: null, ms: 0 })).toBe(
      "Labelled simple as before; nothing asked",
    );
    expect(labelled({ path: "route", model: null, label: "simple", percent: null, cached: false, why: null, ms: 9 })).toBe("Labelled simple");
    expect(labelled({ path: "route", model: null, label: "simple", percent: 64, cached: false, why: null, ms: null })).toBe("Labelled simple, 64% sure");
    expect(labelled({ path: "route", model: null, label: "else", percent: null, cached: false, why: null, ms: null })).toBe("Takes Else: no label fits");
    expect(labelled(undefined)).toBe("Took the branch shown");
  });

  it("lists a classify step a request passed with the branch it took", () => {
    const root = fromRoute({
      type: "classify",
      model: "cm_luna",
      branches: [
        { label: "simple", description: "Easy.", step: modelRoute("cm_haiku") },
        { label: "complex", description: "Hard.", step: modelRoute("cm_sonnet") },
      ],
      else: modelRoute("cm_sonnet"),
    });
    const steps = passed(root, parseRoute('"route";classify;model="openai/gpt-6-luna";label="else";else="unsure", "route.else";status=200'));
    expect(steps.map((p) => (p.kind === "decision" ? `${p.step.type}:${p.taken}` : p.path))).toEqual(["classify:else", "route.else"]);
  });
});
