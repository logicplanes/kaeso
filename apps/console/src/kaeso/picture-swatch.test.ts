import { afterEach, describe, expect, it, vi } from "vitest";
import { pictureSwatches } from "./picture-swatch";

// A picture whose 16px drawing is all one colour, read through a stand-in canvas: happy-dom draws nothing.
function drawn(pixel: [number, number, number, number] | "tainted" | "no canvas", outcome: "load" | "error" = "load") {
  class FakeImage {
    onload: (() => void) | null = null;
    onerror: (() => void) | null = null;
    set src(_: string) {
      queueMicrotask(() => (outcome === "load" ? this.onload?.() : this.onerror?.()));
    }
  }
  vi.stubGlobal("Image", FakeImage);
  const canvas = document.createElement("canvas");
  const context = {
    canvas,
    drawImage: vi.fn(),
    getImageData: () => {
      if (pixel === "tainted") throw new DOMException("The canvas has been tainted by cross-origin data.", "SecurityError");
      return { data: Uint8ClampedArray.from({ length: 16 * 16 * 4 }, (_, i) => (pixel as number[])[i % 4] ?? 0) };
    },
  };
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue((pixel === "no canvas" ? null : context) as unknown as ImageBitmapRenderingContext);
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("pictureSwatches", () => {
  it("finds the swatches nearest a picture's colour, nearest first", async () => {
    drawn([20, 184, 166, 255]);
    expect((await pictureSwatches("/avatars/teal"))?.[0]).toBe(2);
    drawn([37, 99, 235, 255]);
    expect((await pictureSwatches("/avatars/blue"))?.[0]).toBe(0);
  });

  it("reads nothing from a picture that doesn't load, is transparent, comes from another origin or can't be drawn", async () => {
    drawn([20, 184, 166, 255], "error");
    expect(await pictureSwatches("/avatars/gone")).toBeNull();
    drawn([20, 184, 166, 0]);
    expect(await pictureSwatches("/avatars/clear")).toBeNull();
    drawn("tainted");
    expect(await pictureSwatches("https://avatars.example/a.png")).toBeNull();
    drawn("no canvas");
    expect(await pictureSwatches("/avatars/x")).toBeNull();
  });

  it("finds no swatch for a grey picture", async () => {
    drawn([128, 128, 128, 255]);
    expect(await pictureSwatches("/avatars/grey")).toEqual([]);
  });
});
