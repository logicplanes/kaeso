import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { LimitMeter, UsageBreakdown } from "./usage.js";
import { phone } from "../../../test/phone.js";
import { LocaleProvider, type UiMessages } from "../../i18n/index.js";
import de from "../../i18n/locales/de.js";
import zhCN from "../../i18n/locales/zh-CN.js";

describe("UsageBreakdown", () => {
  it("says no number while its tokens load, and keeps every kind in its place", () => {
    const { container, rerender } = render(<UsageBreakdown loading tokens={{ input: 0, output: 0 }} />);
    expect(container.firstElementChild).toHaveAttribute("aria-busy", "true");
    expect([...container.querySelectorAll("dt")].map((e) => e.textContent)).toEqual(["Input", "Output"]);
    expect([...container.querySelectorAll("dd")].map((e) => e.textContent)).toEqual(["", ""]);
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
    rerender(<UsageBreakdown tokens={{ input: 0, output: 0 }} />);
    expect([...container.querySelectorAll("dd")].map((e) => e.textContent)).toEqual(["0", "0"]);
  });

  it("names the kinds that were used and lists every kind it's given", () => {
    render(<UsageBreakdown tokens={{ input: 1_200_000, output: 300_000, cacheRead: 0, cacheWrite: 0, reasoning: 0 }} />);
    expect(screen.getByRole("img", { name: "Tokens: Input 1,200,000, Output 300,000" })).toBeInTheDocument();
    expect(screen.getByText("1.2M")).toHaveAccessibleName("1,200,000 tokens");
    expect(screen.getByText("1.2M")).toHaveAttribute("tabindex", "0");
    expect(screen.getAllByText("0")).toHaveLength(3);
  });

  it("leaves kinds that can't apply out of the list, such as all but input for embeddings", () => {
    render(<UsageBreakdown tokens={{ input: 8 }} />);
    expect(screen.getByText("Input")).toBeInTheDocument();
    expect(screen.queryByText("Output")).toBeNull();
    expect(screen.queryByText("Reasoning")).toBeNull();
  });

  it.each<[string, UiMessages, string, string]>([
    ["en", {}, "103M", "103,000,000 tokens"],
    ["de", de, "103\u00a0Mio.", "103.000.000 Token"],
    ["zh-CN", zhCN, "1.03亿", "103,000,000 个 Token"],
  ])("%s: writes 103 million input tokens as %s, the exact count on hover", (locale, messages, shown, exact) => {
    render(
      <LocaleProvider locale={locale} messages={messages}>
        <UsageBreakdown tokens={{ input: 103_000_000, output: 51_000 }} />
      </LocaleProvider>,
    );
    expect(screen.getByText(shown.replace(/\u00a0/g, " "))).toHaveAccessibleName(exact);
  });

  it("draws an empty track when nothing was used", () => {
    const { container } = render(<UsageBreakdown tokens={{}} />);
    expect(container.querySelector("[role=img]")?.children).toHaveLength(0);
    expect(container.querySelector("[role=img]")).toHaveClass("bg-fill-2");
  });

  it("edges cache read in input's blue and keeps every segment's color in forced colors", () => {
    const { container } = render(<UsageBreakdown tokens={{ input: 10, cacheRead: 5 }} />);
    const [input, cache] = [...container.querySelectorAll<HTMLElement>("[role=img] > span")];
    expect(input).toHaveClass("data-mark");
    expect(input?.style.boxShadow).toBe("");
    expect(cache?.style.background).toBe("var(--k-viz-1-soft)");
    expect(cache?.style.boxShadow).toBe("inset 0 0 0 1px var(--k-viz-1)");
  });
});

describe("LimitMeter", () => {
  it("on a phone says what happened, how much and when it starts over in whole lines, none beginning with a dot", () => {
    phone();
    render(<LimitMeter kind="spend" scope="Spend budget" window="Per month" used={7290} limit={90} valueLabel="$7,290.13 of $90.00" resets="Resets 1 Jan" />);
    const over = screen.getByText("Over the limit, requests refused");
    expect(over).toHaveClass("max-sm:block");
    expect(over.parentElement).toHaveTextContent("Over the limit, requests refused$7,290.13 of $90.00 · Per month");
    vi.restoreAllMocks();
  });
  it("shows a hard limit with its window and reset", () => {
    const { container } = render(
      <LimitMeter kind="spend" scope="Production" window="per month" used={400} limit={500} valueLabel="$400.00 of $500.00" resets="Resets 1 Nov" />,
    );
    expect(screen.getByRole("meter", { name: "Production, spend limit" })).toHaveAttribute("aria-valuenow", "80");
    expect(screen.getByText("Hard")).toHaveAccessibleDescription("Refuses requests once it is used up.");
    expect(container).not.toHaveTextContent("Over the limit");
    expect(container).toHaveTextContent("$400.00 of $500.00 · per monthResets 1 Nov");
  });

  it("shows a soft limit, and a zero limit as empty", () => {
    render(<LimitMeter kind="tokens" scope="Docs search" window="per day" used={10} limit={0} valueLabel="10 tokens" hard={false} />);
    expect(screen.getByText("Soft")).toHaveAccessibleDescription("Alerts only; requests continue past it.");
    expect(screen.getByRole("meter", { name: "Docs search, tokens limit" })).toHaveAttribute("aria-valuenow", "0");
    render(<LimitMeter kind="requests" scope={<b>All</b>} window="per minute" used={1} limit={10} valueLabel="1" />);
    expect(screen.getByRole("meter", { name: "requests limit" })).toBeInTheDocument();
  });

  it("says when it is over, and what happens to requests", () => {
    const { rerender } = render(<LimitMeter kind="spend" scope="Checkout" window="Per month" used={1200} limit={500} valueLabel="$1,200.00 of $500.00" />);
    expect(screen.getByText("Over the limit, requests refused")).toHaveClass("text-danger-text");
    rerender(<LimitMeter kind="spend" scope="Checkout" window="Per month" used={1200} limit={500} valueLabel="$1,200.00 of $500.00" hard={false} />);
    expect(screen.getByText("Over the limit, alerts only")).toHaveClass("text-warning-text");
  });
});
