import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Meter, Progress } from "./meter.js";
import { meterColor } from "./state.js";
import { neutral, semantic, viz } from "@logicplanes/kaeso-tokens";

const lum = (hex: string) => {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
};
const ratio = (a: string, b: string) => {
  const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p);
  return (x! + 0.05) / (y! + 0.05);
};

describe("Meter", () => {
  it("turns amber at 80%, whatever its alerts, and red at the limit, steps its value up to the text color and says so to screen readers", () => {
    const bar = () => screen.getByRole("meter").querySelector(".data-mark");
    const meter = (value: number, valueLabel: string, hard = true) => (
      <Meter label="Monthly budget" value={value} valueLabel={valueLabel} thresholds={[0.5, 0.95]} hard={hard} caption="Resets in 12 days" />
    );
    const { rerender } = render(meter(0.61, "$30.50 of $50.00"));
    expect(screen.getByRole("meter")).toHaveAttribute("aria-valuetext", "$30.50 of $50.00");
    expect(screen.getByText("$30.50 of $50.00")).toHaveClass("text-fg-secondary");
    expect(bar()).toHaveClass("bg-viz-1");
    rerender(meter(0.8, "$40.00 of $50.00"));
    expect(screen.getByRole("meter")).toHaveAttribute("aria-valuetext", "$40.00 of $50.00, near the limit");
    expect(screen.getByText("$40.00 of $50.00")).toHaveClass("text-fg");
    expect(screen.getByText("Resets in 12 days")).toHaveClass("text-fg-secondary");
    expect(bar()).toHaveClass("bg-viz-2");
    rerender(meter(1, "$50.00 of $50.00"));
    expect(screen.getByRole("meter")).toHaveAttribute("aria-valuetext", "$50.00 of $50.00, limit reached");
    expect(bar()).toHaveClass("bg-danger");
    rerender(meter(1.1, "$55.00 of $50.00", false));
    expect(screen.getByRole("meter")).toHaveAttribute("aria-valuetext", "$55.00 of $50.00, limit reached");
    expect(bar(), "nothing is refused where a limit only alerts").toHaveClass("bg-viz-2");
  });
  it("shows a use too small to draw, and nothing where there is none or it isn't known", () => {
    const bar = () => screen.getByRole("meter").querySelector(".data-mark");
    const { rerender } = render(<Meter aria-label="Budget" value={0.003} />);
    expect(bar()).toHaveClass("min-w-2");
    rerender(<Meter aria-label="Budget" value={0} />);
    expect(bar()).not.toHaveClass("min-w-2");
    expect(screen.getByRole("meter")).toHaveAttribute("aria-valuetext", "0%");
    rerender(<Meter aria-label="Budget" value={Number.NaN} />);
    expect(bar()).toHaveStyle({ width: "0%" });
    expect(screen.getByRole("meter")).toHaveAttribute("aria-valuenow", "0");
    expect(screen.getByRole("meter")).toHaveAttribute("aria-valuetext", "No data");
  });
  it("reads out the value it is given in words when the value shown is not plain text", () => {
    const shown = <span aria-hidden>10.6M of 100M</span>;
    const { rerender } = render(<Meter label="Per day" value={0.106} valueLabel={shown} valueText="10,624,184 of 100,000,000" />);
    expect(screen.getByText("10.6M of 100M")).toBeInTheDocument();
    expect(screen.getByRole("meter")).toHaveAttribute("aria-valuetext", "10,624,184 of 100,000,000");
    rerender(<Meter label="Per day" value={0.9} valueLabel={shown} valueText="90,000,000 of 100,000,000" thresholds={[0.8]} />);
    expect(screen.getByRole("meter")).toHaveAttribute("aria-valuetext", "90,000,000 of 100,000,000, near the limit");
  });
  it("parts its track at each alert under the bar, but not at its end, and says where they are", async () => {
    const user = userEvent.setup();
    render(<Meter label="Requests" value={0.4} thresholds={[1, 0.8, 0.5]} />);
    const meter = screen.getByRole("meter");
    const parts = [...meter.querySelectorAll<HTMLElement>(".bar-track")].map((part) => Number(part.style.flexGrow).toFixed(1));
    expect(parts).toEqual(["0.5", "0.3", "0.2"]);
    expect(meter).toHaveAttribute("aria-description", "Alerts at 50%, 80%, 100%");
    await user.hover(meter);
    expect(await screen.findByRole("tooltip")).toHaveTextContent("Alerts at 50%, 80%, 100%");
  });
  it("is one piece without alerts, and nothing to point at", () => {
    render(<Meter label="Requests" value={0.4} />);
    expect(screen.getByRole("meter").querySelectorAll(".bar-track")).toHaveLength(1);
    expect(screen.getByRole("meter")).not.toHaveAttribute("aria-description");
  });
  it("keeps a plain share in series 1, however full it is", () => {
    for (const value of [0.1, 0.9, 1]) {
      const { unmount } = render(<Meter aria-label="Share of the cost" tone="neutral" value={value} />);
      expect(screen.getByRole("meter").querySelector(".width-motion")).toHaveClass("bg-viz-1");
      expect(screen.getByRole("meter")).not.toHaveAttribute("aria-valuetext", expect.stringContaining("limit"));
      unmount();
    }
  });
  it("ends its bar at 3:1 or more against the track in both themes, in every state", () => {
    const track = { light: neutral["fill-2"].light, dark: neutral["fill-3"].dark };
    const fills = { "bg-viz-1": viz[0]!, "bg-viz-2": viz[1]!, "bg-danger": semantic.danger.solid } as const;
    for (const value of [0.4, 0.9, 1.2]) {
      const fill = fills[meterColor(value) as keyof typeof fills];
      expect(ratio(fill.light, track.light)).toBeGreaterThanOrEqual(3);
      expect(ratio(fill.dark, track.dark)).toBeGreaterThanOrEqual(3);
    }
  });
});

describe("Progress", () => {
  it("is a bar with an amount, and keeps its size without one", () => {
    const { rerender } = render(<Progress aria-label="Uploading" />);
    expect(screen.getByRole("progressbar")).not.toHaveAttribute("aria-valuenow");
    expect(screen.getByRole("progressbar").firstElementChild).toHaveClass("animate-indeterminate");
    expect(screen.getByRole("progressbar")).toHaveClass("h-6");
    rerender(<Progress aria-label="Uploading" value={0.4} />);
    expect(screen.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "40");
    expect(screen.getByRole("progressbar")).toHaveClass("h-6");
  });
  it("is named after its label and reads its amount as it is written", () => {
    render(<Progress label="Calls" value={0.75} valueLabel="3 of 4" />);
    expect(screen.getByRole("progressbar", { name: "Calls" })).toHaveAttribute("aria-valuetext", "3 of 4");
  });
});
