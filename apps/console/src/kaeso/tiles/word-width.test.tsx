import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const pen = { font: "", measureText: vi.fn((words: string) => ({ width: words.length * 7.4 })) };
let heard: (() => void) | undefined;
let come: () => void = () => {};
const fonts = {
  check: vi.fn(() => false),
  load: vi.fn(() => new Promise<void>((done) => (come = done))),
  addEventListener: vi.fn((_: string, tell: () => void) => (heard = tell)),
  removeEventListener: vi.fn(),
};

describe("how wide words are", () => {
  beforeEach(() => {
    vi.resetModules();
    vi.spyOn(window, "getComputedStyle").mockReturnValue({ fontFamily: '"Inter Variable", "Inter Fallback", sans-serif' } as CSSStyleDeclaration);
    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(pen as unknown as null);
    Object.defineProperty(document, "fonts", { configurable: true, value: fonts });
    fonts.check.mockReturnValue(false);
    pen.measureText.mockReset().mockImplementation((words: string) => ({ width: words.length * 7.4 }));
  });
  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
    Reflect.deleteProperty(document, "fonts");
  });

  it("is measured in the page's own type, every digit as the widest, and kept", async () => {
    fonts.check.mockReturnValue(true);
    const { wide } = await import("./word-width");
    expect(wide("$12")).toBe(24);
    expect(pen.measureText).toHaveBeenLastCalledWith("$00");
    expect(pen.font).toMatch(/^500 14px /);
    wide("$34");
    expect(pen.measureText).toHaveBeenCalledTimes(1);
    wide("$56", 12);
    expect(pen.font).toMatch(/^500 12px /);
  });

  async function drawn() {
    const { useWordWidth, wide } = await import("./word-width");
    const seen = new Set<unknown>();
    function Words() {
      const width = useWordWidth();
      seen.add(width);
      return <p>{width("abc")}</p>;
    }
    return { ...render(<Words />), seen, wide };
  }

  it("has room to spare until the type is there, and stays as told where that was enough", async () => {
    const { seen, unmount, wide } = await drawn();
    expect(screen.getByText("26")).toBeInTheDocument();
    act(() => heard?.());
    expect(seen.size, "another typeface came").toBe(1);
    fonts.check.mockReturnValue(true);
    act(() => heard?.());
    expect(seen.size).toBe(1);
    expect(wide("abc")).toBe(26);
    expect(wide("abcd"), "words told later have no more than they need").toBe(31);
    unmount();
    expect(fonts.removeEventListener).toHaveBeenCalled();
  });

  it("is told anew where the type turns out wider than that", async () => {
    const { seen } = await drawn();
    fonts.check.mockReturnValue(true);
    pen.measureText.mockImplementation((words: string) => ({ width: words.length * 9 }));
    act(() => heard?.());
    expect(seen.size).toBe(2);
    expect(screen.getByText("28")).toBeInTheDocument();
  });

  it("says once the typeface is there, or can't be had", async () => {
    const { useTypeIn } = await import("./word-width");
    const There = () => <p>{useTypeIn() ? "there" : "waits"}</p>;
    const { unmount } = render(<There />);
    expect(screen.getByText("waits")).toBeInTheDocument();
    expect(fonts.load, "the device's own may not be there, which would fail").toHaveBeenCalledWith('500 14px "Inter Variable"');
    await act(async () => come());
    expect(screen.getByText("there")).toBeInTheDocument();
    unmount();
    fonts.load.mockRejectedValueOnce(new Error("no way to it"));
    render(<There />);
    expect(await screen.findByText("there")).toBeInTheDocument();
  });
});
