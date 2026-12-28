import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { Dialog } from "../components/dialog/dialog.js";
import { Input } from "../components/input/input.js";
import { Sheet } from "../components/sheet/sheet.js";

interface Run {
  el: Element;
  finish: () => void;
}
let runs: Run[] = [];

function Owner({ sheet = false }: { sheet?: boolean }) {
  const [open, setOpen] = useState(true);
  const body = (
    <>
      <Input label="Name" defaultValue="" />
      <button type="button" onClick={() => setOpen(false)}>
        Remove
      </button>
    </>
  );
  if (!open) return null;
  return sheet ? (
    <Sheet open title="checkout-web">
      {body}
    </Sheet>
  ) : (
    <Dialog open title="Rename key">
      {body}
    </Dialog>
  );
}
const copy = () => document.querySelector<HTMLElement>("[inert]:has([data-dialog-body])");
const remove = async () => {
  fireEvent.click(screen.getByRole("button", { name: "Remove" }));
  await act(async () => {});
};

beforeEach(() => {
  runs = [];
  document.documentElement.setAttribute("data-k-pointer", "");
  vi.stubGlobal("matchMedia", (media: string) => ({ matches: false, media, addEventListener() {}, removeEventListener() {} }));
  Object.assign(Element.prototype, {
    animate(this: Element) {
      let finish = () => {};
      const finished = new Promise<void>((resolve) => (finish = resolve));
      runs.push({ el: this, finish });
      return { finished, cancel() {}, pause() {}, play() {} };
    },
    getAnimations: () => [],
  });
});
afterEach(() => {
  document.documentElement.removeAttribute("data-k-pointer");
  Reflect.deleteProperty(Element.prototype, "animate");
  Reflect.deleteProperty(Element.prototype, "getAnimations");
  vi.unstubAllGlobals();
});

describe("a layer its owner removes while it is open", () => {
  it.each([false, true])("plays its way out as a copy nothing can reach, with what was typed (sheet: %s)", async (sheet) => {
    render(<Owner sheet={sheet} />);
    fireEvent.change(await screen.findByRole("textbox", { name: "Name" }), { target: { value: "checkout-web" } });
    await remove();
    const left = copy()!;
    expect(left.querySelector("input")!.value).toBe("checkout-web");
    expect(left.querySelector("[role], [id], [data-open], [data-phone-layer]"), "no second dialog for the page to find").toBeNull();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(runs.length).toBeGreaterThan(0);
    for (const run of runs) run.finish();
    await act(async () => {});
    expect(copy()).toBeNull();
  });
  it("goes at once after a key, and with reduced motion", async () => {
    document.documentElement.removeAttribute("data-k-pointer");
    const first = render(<Owner />);
    await screen.findByRole("dialog");
    await remove();
    expect(copy()).toBeNull();
    first.unmount();
    document.documentElement.setAttribute("data-k-pointer", "");
    vi.stubGlobal("matchMedia", (media: string) => ({ matches: media.includes("reduce"), media, addEventListener() {}, removeEventListener() {} }));
    render(<Owner />);
    await screen.findByRole("dialog");
    await remove();
    expect(copy()).toBeNull();
  });

  it("leaves the choice to the radios that are still there: its own are in no group with them", async () => {
    render(
      <>
        <input type="radio" name="scope" aria-label="On the page" defaultChecked />
        <Owner />
      </>,
    );
    screen
      .getByRole("dialog", { hidden: true })
      .querySelector("[data-dialog-body]")!
      .insertAdjacentHTML(
        "beforeend",
        '<form id="f"></form><label for="r">One</label><input id="r" type="radio" name="scope" form="f"><p aria-live="polite">Saved</p>',
      );
    await remove();
    expect(copy()).not.toBeNull();
    expect(copy()!.querySelectorAll("[name], [form], [for], [aria-live]")).toHaveLength(0);
    expect(screen.queryByRole("textbox", { name: "Name" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Remove" })).toBeNull();
    expect(screen.getByLabelText("On the page")).toBeChecked();
  });

  it("isn't taken for a dialog by the one that takes its place", async () => {
    render(<Owner />);
    await act(async () => {});
    await remove();
    expect(copy()).not.toBeNull();
    expect(copy()?.querySelector("[data-dialog-frame]")).toBeNull();
    expect(document.querySelector("[data-dialog-frame]")).toBeNull();
  });
});
