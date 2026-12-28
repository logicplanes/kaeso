import { afterEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { scrollEdges } from "./scroll-edges.js";
import { listStyle } from "./use-layout-width.js";
import { CommandList } from "../components/command-list/command-list.js";
import { Dialog } from "../components/dialog/dialog.js";

const sized = (el: HTMLElement, content: number, seen: number) => {
  Object.defineProperty(el, "scrollHeight", { configurable: true, value: content });
  Object.defineProperty(el, "clientHeight", { configurable: true, value: seen });
};
const edge = (el: HTMLElement, at: "start" | "end") => el.style.getPropertyValue(`--scroll-area-overflow-y-${at}`);

afterEach(() => vi.restoreAllMocks());

describe("scrollEdges", () => {
  it("says at each edge how much more there is, up to the reach of the fade, and nothing where the list ends", () => {
    render(<ul ref={scrollEdges} aria-label="Keys" />);
    const list = screen.getByRole("list", { name: "Keys" });
    sized(list, 500, 200);
    fireEvent.scroll(list);
    expect([edge(list, "start"), edge(list, "end")]).toEqual(["", "44px"]);
    list.scrollTop = 100;
    fireEvent.scroll(list);
    expect([edge(list, "start"), edge(list, "end")]).toEqual(["44px", "44px"]);
    list.scrollTop = 290;
    fireEvent.scroll(list);
    expect(edge(list, "end")).toBe("10px");
    list.scrollTop = 300;
    fireEvent.scroll(list);
    expect([edge(list, "start"), edge(list, "end")]).toEqual(["44px", ""]);
  });

  it("reaches further where rows are as high as a finger", () => {
    vi.spyOn(window, "matchMedia").mockImplementation((media) => ({ matches: media.includes("coarse"), media }) as MediaQueryList);
    render(<ul ref={scrollEdges} aria-label="Keys" />);
    const list = screen.getByRole("list", { name: "Keys" });
    sized(list, 500, 200);
    fireEvent.scroll(list);
    expect(edge(list, "end")).toBe("72px");
  });

  it("looks again when what is typed leaves other rows", async () => {
    const { rerender } = render(<ul ref={scrollEdges} aria-label="Keys" />);
    const list = screen.getByRole("list", { name: "Keys" });
    sized(list, 500, 200);
    rerender(
      <ul ref={scrollEdges} aria-label="Keys">
        <li>checkout-web</li>
      </ul>,
    );
    await act(async () => {});
    expect(edge(list, "end")).toBe("44px");
  });
});

describe("where the fades lie", () => {
  it("covers the list's own padding, and begins under the head of a phone's sheet", () => {
    render(
      <ul ref={scrollEdges} aria-label="Keys" style={{ paddingTop: 6, paddingBottom: 20 }}>
        <li data-layer-handle="">Sort</li>
      </ul>,
    );
    const list = screen.getByRole("list", { name: "Keys" });
    expect(["top", "start", "end"].map((name) => list.style.getPropertyValue(`--k-more-${name}`))).toEqual(["0px", "-6px", "-20px"]);
  });
  it("says it in a dialog without buttons with the fade, and with a line over the buttons of one that has them", () => {
    const { rerender } = render(
      <Dialog inline title="Keyboard shortcuts">
        rows
      </Dialog>,
    );
    const body = () => document.querySelector<HTMLElement>("[data-dialog-body]")!;
    expect(body()).toHaveClass("scroll-more");
    sized(body(), 500, 200);
    fireEvent.scroll(body());
    expect(edge(body(), "end")).toBe("44px");
    rerender(
      <Dialog inline title="Rename key" footer={<button type="button">Save</button>}>
        rows
      </Dialog>,
    );
    expect(body()).not.toHaveClass("scroll-more");
  });
});

describe("a list under a field", () => {
  it("shows ten rows and a half on a page, six and a half in a dialog, as many as on a page where they have sentences", () => {
    expect([listStyle(200, false).maxHeight, listStyle(200, true).maxHeight, listStyle(200, true, true).maxHeight]).toEqual([
      "min(var(--available-height), 351px)",
      "min(var(--available-height), 223px)",
      "min(var(--available-height), 351px)",
    ]);
  });
});

describe("a CommandList in a dialog", () => {
  const list = (
    <CommandList
      aria-label="Providers"
      height="inline"
      value={null}
      onSelect={() => {}}
      groups={[{ id: "all", items: [{ value: "anthropic", label: "Anthropic" }] }]}
    />
  );
  const frame = () => screen.getByRole("listbox", { name: "Providers" }).parentElement!;
  it("stands on the dialog's own plate, from edge to edge, without a frame in it", () => {
    render(
      <Dialog inline title="Connect a provider">
        {list}
      </Dialog>,
    );
    expect(frame()).toHaveClass("list-flush");
    expect(frame()).not.toHaveClass("shadow-xs");
    expect(screen.getByRole("combobox").parentElement).toHaveClass("px-20");
  });
  it("keeps its frame on a page", () => {
    render(list);
    expect(frame()).toHaveClass("shadow-xs", "rounded-group");
    expect(frame()).not.toHaveClass("list-flush");
  });
});
