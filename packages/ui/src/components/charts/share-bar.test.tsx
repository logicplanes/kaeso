import { describe, expect, it } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { ShareBar } from "./share-bar.js";
import { TOKEN_KIND_ORDER, tokenKindColor, tokenKindLabel } from "./token-kinds.js";
import { LocaleProvider, type UiMessages } from "../../i18n/index.js";
import de from "../../i18n/locales/de.js";
import zhCN from "../../i18n/locales/zh-CN.js";

const entries = () =>
  within(screen.getByRole("list", { name: "Legend" }))
    .getAllByRole("listitem")
    .map((li) => li.textContent);
const parts = (c: HTMLElement) => [...c.querySelectorAll<HTMLElement>("[role=img] > span")];
const tooltip = (c: HTMLElement) => c.querySelector("[role=presentation]");
const mouse = { pointerType: "mouse" };

describe("ShareBar with tokens", () => {
  it("keeps every kind's name in its place and says no number while the counts load", () => {
    const { rerender } = render(<ShareBar loading tokens={{ input: 0, output: 0 }} />);
    expect(entries()).toEqual(["Input", "Output"]);
    expect(screen.queryByRole("img")).toBeNull();
    rerender(<ShareBar tokens={{ input: 0, output: 0 }} />);
    expect(entries()).toEqual(["Input0", "Output0"]);
    expect(screen.getByRole("img", { name: "Tokens: Input 0 (0%), Output 0 (0%)" })).toBeInTheDocument();
  });

  it("lists the kinds it's given in their order, and leaves out those that can't apply", () => {
    render(<ShareBar tokens={{ output: 300_000, input: 1_200_000, cacheRead: 0 }} />);
    expect(screen.getByRole("img", { name: "Tokens: Input 1,200,000 (80%), Output 300,000 (20%)" })).toBeInTheDocument();
    expect(entries()).toEqual(["Input80%1.2M", "Cache read0", "Output20%300K"]);
  });

  it.each<[string, UiMessages, string, string]>([
    ["en", {}, "103M", "103,000,000"],
    ["de", de, "103 Mio.", "103.000.000"],
    ["zh-CN", zhCN, "1.03亿", "103,000,000"],
  ])("%s: writes 103 million as %s, the exact count under the pointer", (locale, messages, shown, exact) => {
    const { container } = render(
      <LocaleProvider locale={locale} messages={messages}>
        <ShareBar tokens={{ input: 103_000_000, output: 51_000 }} />
      </LocaleProvider>,
    );
    fireEvent.pointerMove(screen.getByText(shown), mouse);
    expect(tooltip(container)).toHaveTextContent(exact);
  });

  it("edges cache read in input's blue and keeps every part's color in forced colors", () => {
    const { container } = render(<ShareBar tokens={{ input: 10, cacheRead: 5 }} />);
    const [input, cache] = parts(container);
    expect(input).toHaveClass("data-mark");
    expect(input?.style.boxShadow).toBe("");
    expect(cache?.style.background).toBe("var(--k-viz-1-soft)");
    expect(cache?.style.boxShadow).toBe("inset 0 0 0 1px var(--k-viz-1)");
  });
});

describe("the kinds of tokens", () => {
  it("have names and stable colors, thin or full", () => {
    expect(TOKEN_KIND_ORDER.map((k) => tokenKindLabel(k))).toEqual(["Input", "Cache read", "Cache write", "Output", "Reasoning"]);
    expect(tokenKindColor("input", true)).not.toBe(tokenKindColor("input"));
  });
});
