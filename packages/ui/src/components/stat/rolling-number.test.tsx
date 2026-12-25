import { describe, expect, it } from "vitest";
import { render } from "@testing-library/react";
import de from "../../i18n/locales/de.js";
import { LocaleProvider } from "../../i18n/index.js";
import { RollingNumber } from "./rolling-number.js";

/** What each drawn character is: a digit's window by the digit it shows, or the character. */
const drawn = (container: HTMLElement) =>
  [...(container.querySelector("[aria-hidden]")?.children ?? [])].map((el) => ({
    el,
    c: el.getAttribute("data-char") ?? (el.firstElementChild as HTMLElement).style.getPropertyValue("--k-digit"),
  }));

function change(from: string, to: string, locale = "en") {
  const page = (value: string) => (
    <LocaleProvider locale={locale} messages={locale === "de" ? de : {}}>
      <RollingNumber value={value} />
    </LocaleProvider>
  );
  const { container, rerender } = render(page(from));
  const before = new Set(drawn(container).map((d) => d.el));
  rerender(page(to));
  expect(container.querySelector(".sr-only")?.textContent).toBe(to);
  const after = drawn(container);
  expect(after.map((d) => d.c).join("")).toBe(to);
  return after.map((d) => (before.has(d.el) ? "·" : d.c)).join("");
}

describe("a rolling number", () => {
  it.each([
    ["$89.27", "$191.72", "·1·····"],
    ["↑5%", "↑1.1%", "··.1·"],
    ["↑8.6%", "↑12%", "·1··"],
    ["9,384", "12,676", "1·····"],
    ["999", "1,234", "1,···"],
    ["62.5M", "149.2M", "1·····"],
    ["1 min 30 s", "1 min 45 s", "··········"],
    ["↑1.1%", "↓1.1%", "↓····"],
  ])("brings in only what is new from %s to %s, so a sign that stays stands still", (from, to, joined) => {
    expect(change(from, to)).toBe(joined);
  });

  it("counts from the decimal mark of the page's language", () => {
    expect(change("89,27 $", "1.191,72 $", "de")).toBe("1.1·······");
    expect(change("9.384", "12.676", "de")).toBe("1·····");
  });

  it("keeps a character of two code units whole", () => {
    expect(change("𞋿9", "𞋿12")).toBe("·1·");
  });
});
