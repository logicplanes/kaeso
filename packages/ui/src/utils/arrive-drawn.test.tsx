import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { Dialog } from "../components/dialog/dialog.js";
import { arriveDrawn } from "./arrive-drawn.js";

const root = document.documentElement;
let frames: FrameRequestCallback[] = [];
const frame = () => act(async () => frames.splice(0).forEach((run) => run(0)));

beforeEach(() => {
  frames = [];
  vi.stubGlobal("requestAnimationFrame", (run: FrameRequestCallback) => frames.push(run));
  vi.stubGlobal("cancelAnimationFrame", (id: number) => void (frames[id - 1] = () => {}));
  root.setAttribute("data-k-pointer", "");
});
afterEach(() => {
  root.removeAttribute("data-k-pointer");
  vi.unstubAllGlobals();
});

describe("arriveDrawn", () => {
  const dialog = () => screen.getByRole("dialog");
  const open = () =>
    render(
      <Dialog open title="Rename key">
        rows
      </Dialog>,
    );

  it("keeps a layer where it comes from for the frame that draws it, and lets it go in the next", async () => {
    open();
    expect(dialog()).toHaveAttribute("data-arriving");
    await frame();
    expect(dialog()).not.toHaveAttribute("data-starting-style");
    expect(dialog()).toHaveAttribute("data-arriving");
    await frame();
    expect(dialog()).not.toHaveAttribute("data-arriving");
  });
  it("doesn't hold what a key opened: that is there at once", () => {
    root.removeAttribute("data-k-pointer");
    open();
    expect(dialog()).not.toHaveAttribute("data-arriving");
  });
  it("holds neither a layer that is there already nor one that comes at once", () => {
    const el = document.createElement("div");
    document.body.append(el);
    arriveDrawn(null);
    arriveDrawn(el);
    expect(el).not.toHaveAttribute("data-arriving");
    el.setAttribute("data-starting-style", "");
    el.setAttribute("data-instant", "click");
    arriveDrawn(el);
    expect(el).not.toHaveAttribute("data-arriving");
    el.removeAttribute("data-instant");
    arriveDrawn(el);
    expect(el).toHaveAttribute("data-arriving");
    el.remove();
  });
});
