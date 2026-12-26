import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { leaveLiquidGlass } from "./liquid-glass";

describe("Liquid Glass, a look of earlier apps for Mac", () => {
  const ASKED = [{ type: "appearance", sidebar: "translucent" }];
  let posted: Record<string, unknown>[];
  let sidebar: string;

  const inAnEarlierApp = (look: string) => {
    sidebar = look;
    const post = (message: Record<string, unknown>) => posted.push(message);
    const shell = { platform: "macos", post, appearance: { transparency: 0.8, styles: ["translucent", "glass", "solid"] } };
    Object.defineProperty(shell.appearance, "sidebar", { get: () => sidebar });
    Object.defineProperty(window, "kaesoShell", { configurable: true, value: shell });
  };
  // The app tells the page about every change of its look.
  const reports = (look: string) => {
    sidebar = look;
    window.dispatchEvent(new CustomEvent("kaeso:shell", { detail: { type: "appearance", sidebar: look } }));
  };

  beforeEach(() => {
    posted = [];
    vi.spyOn(window, "addEventListener");
  });
  afterEach(() => {
    for (const [type, listener] of vi.mocked(window.addEventListener).mock.calls) window.removeEventListener(type, listener);
    vi.restoreAllMocks();
    Reflect.deleteProperty(window, "kaesoShell");
  });

  it("is left for the translucent look, asked for once and without a word about the transparency", () => {
    inAnEarlierApp("glass");
    leaveLiquidGlass();
    expect(posted).toEqual(ASKED);
    for (const look of ["glass", "translucent", "glass"]) reports(look);
    expect(posted).toEqual(ASKED);
  });

  it("is left as well when it only shows once Reduce Transparency is off", () => {
    inAnEarlierApp("solid");
    leaveLiquidGlass();
    expect(posted).toEqual([]);
    for (const look of ["glass", "glass"]) reports(look);
    expect(posted).toEqual(ASKED);
  });

  it("is nothing to an app that shows another look, or to a browser", () => {
    leaveLiquidGlass();
    inAnEarlierApp("translucent");
    leaveLiquidGlass();
    for (const look of ["translucent", "solid", "translucent"]) reports(look);
    expect(posted).toEqual([]);
  });
});
