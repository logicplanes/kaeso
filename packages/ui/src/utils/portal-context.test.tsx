import { afterEach, describe, expect, it } from "vitest";
import { pageBoundary, type BoundaryRect } from "./portal-context.js";

const root = document.documentElement;
afterEach(() => root.style.removeProperty("--k-shell-titlebar"));

describe("pageBoundary", () => {
  it("is the page, and under the title bar in the window of the app for Mac: with the 8px every popup keeps, where dialogs begin", () => {
    Object.defineProperty(root, "clientHeight", { configurable: true, value: 600 });
    const page = pageBoundary() as BoundaryRect;
    expect([page.y, page.height]).toEqual([0, 600]);
    root.style.setProperty("--k-shell-titlebar", "52px");
    expect([page.y, page.height]).toEqual([44, 556]);
    Reflect.deleteProperty(root, "clientHeight");
  });
});
