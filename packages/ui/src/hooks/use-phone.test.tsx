import { readFileSync } from "node:fs";
import { join } from "node:path";
import { render, renderHook, screen } from "@testing-library/react";
import { renderToString } from "react-dom/server";
import { afterEach, describe, expect, it, vi } from "vitest";
import { screenOf } from "../../test/phone.js";
import { matchesOn, type Screen } from "../../test/screen.js";
import { PhoneMarkup } from "../utils/phone-markup.js";
import { BESIDE, useCompact, usePhone } from "./use-compact.js";
import { isPhone, PHONE, useMediaQuery, usePhoneSheet } from "./use-phone.js";

afterEach(() => vi.restoreAllMocks());

const css = readFileSync(join(process.cwd(), "src/styles/kaeso.css"), "utf8");
/** The media query a variant of the stylesheet stands for. */
const variant = (name: string) =>
  (new RegExp(`@custom-variant ${name} \\{\\s+@media ([^{]+?) \\{`).exec(css) ?? new RegExp(`@custom-variant ${name} \\(@media (.+)\\);`).exec(css))![1]!;

const SCREENS: [string, Screen, { phone: boolean; sheet: boolean; compact: boolean }][] = [
  ["a phone held upright", { width: 390, height: 844, touch: true }, { phone: true, sheet: true, compact: true }],
  ["a phone held sideways", { width: 844, height: 390, touch: true }, { phone: true, sheet: false, compact: false }],
  ["639px with a finger", { width: 639, touch: true }, { phone: true, sheet: true, compact: true }],
  ["640px with a finger", { width: 640, touch: true }, { phone: false, sheet: false, compact: false }],
  ["479px high with a finger", { width: 900, height: 479, touch: true }, { phone: true, sheet: false, compact: false }],
  ["480px high with a finger", { width: 900, height: 480, touch: true }, { phone: false, sheet: false, compact: false }],
  ["a tablet", { width: 820, height: 1180, touch: true }, { phone: false, sheet: false, compact: false }],
  ["639px with a mouse", { width: 639 }, { phone: false, sheet: false, compact: true }],
  ["640px with a mouse", { width: 640 }, { phone: false, sheet: false, compact: false }],
  ["a tiny window with a mouse", { width: 320, height: 240 }, { phone: false, sheet: false, compact: true }],
];

describe("what a phone is", () => {
  it.each(SCREENS)("says it of %s, and the stylesheet's variants say the same", (_name, size, expected) => {
    screenOf(size);
    const { result } = renderHook(() => ({ phone: usePhone(), sheet: usePhoneSheet(), compact: useCompact() }));
    expect(result.current).toEqual(expected);
    expect(isPhone()).toBe(expected.phone);
    expect(matchesOn(size, variant("phone")!)).toBe(expected.phone);
    expect(matchesOn(size, variant("foot")!)).toBe(expected.sheet);
  });

  it("is written once in the code and once in the stylesheet, the same", () => {
    expect(variant("phone")).toBe(PHONE);
  });

  it.each([
    ["a small window of 767px", { width: 767 }, false],
    ["a window of 768px, however low", { width: 768, height: 300 }, true],
    ["a tablet held upright", { width: 820, height: 1180, touch: true }, true],
    ["a phone held sideways", { width: 844, height: 390, touch: true }, false],
  ] satisfies [string, Screen, boolean][])("puts a sidebar beside the page of %s: %s", (_name, size, expected) => {
    expect(matchesOn(size, BESIDE)).toBe(expected);
    const query = (name: string) => new RegExp(`@custom-variant ${name} \\{[\\s\\S]*?@media (.+) \\{`).exec(css)![1]!;
    // The stylesheet writes the same in ranges, which leave no gap between two widths.
    const plain = (media: string) =>
      media
        .replaceAll("48rem", "768px")
        .replace(/\((width|height) >= (\d+)px\)/g, "(min-$1: $2px)")
        .replace(/\((width|height) < (\d+)px\)/g, (_, side: string, px: string) => `(max-${side}: ${Number(px) - 1}px)`);
    expect(plain(query("beside"))).toBe(BESIDE);
    expect(matchesOn(size, plain(query("bar")))).toBe(!expected);
  });

  it("hears a device that is turned and a window that is dragged", () => {
    const turn = screenOf({ width: 844, height: 390, touch: true });
    const { result, unmount } = renderHook(() => ({ phone: usePhone(), sheet: usePhoneSheet() }));
    expect(result.current).toEqual({ phone: true, sheet: false });
    turn({ width: 390, height: 844, touch: true });
    expect(result.current).toEqual({ phone: true, sheet: true });
    turn({ width: 390, height: 844 });
    expect(result.current).toEqual({ phone: false, sheet: false });
    unmount();
  });

  it("is no phone on a server, which says what the page asks it to assume", () => {
    const Page = () => <p>{[usePhone(), useMediaQuery("(min-width: 1024px)", true)].join(" ")}</p>;
    expect(renderToString(<Page />)).toContain("false true");
    render(<Page />);
    expect(screen.getByRole("paragraph")).toBeInTheDocument();
  });

  it("is one on a server that draws for a phone", () => {
    const Page = () => <p>{[usePhone(), useCompact(), useMediaQuery("(min-width: 1024px)")].join(" ")}</p>;
    expect(
      renderToString(
        <PhoneMarkup>
          <Page />
        </PhoneMarkup>,
      ),
    ).toContain("true true false");
  });
});
