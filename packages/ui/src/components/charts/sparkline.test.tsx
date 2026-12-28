import { afterEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { Sparkline } from "./sparkline.js";

const DAYS = ["Mon", "Tue", "Wed", "Thu"];
const live = (group: HTMLElement) => group.querySelector("[aria-live]") as HTMLElement;

describe("Sparkline", () => {
  afterEach(() => vi.restoreAllMocks());

  it("draws a trend as one image, a flat line without values and a dot for a single value", () => {
    const { rerender, container } = render(<Sparkline values={[3, 5, 4]} aria-label="Requests per day" />);
    expect(screen.getByRole("img", { name: "Requests per day" })).toBeInTheDocument();
    expect(container.querySelector("[data-dot]")).not.toBeNull();
    rerender(<Sparkline values={[]} aria-label="Requests per day" />);
    expect(container.querySelector("line")).not.toBeNull();
    rerender(<Sparkline values={[7]} fluid height={48} aria-label="Requests per day" />);
    expect(container.querySelectorAll("path")).toHaveLength(1);
  });

  it("starts a rate's scale at zero, so a small change stays small", () => {
    const heights = (container: HTMLElement) =>
      [...(container.querySelector("[data-line]")?.getAttribute("d") ?? "").matchAll(/,([\d.]+)/g)].map((m) => Number(m[1]));
    const { rerender, container } = render(<Sparkline fluid height={48} values={[0.47, 0.49]} aria-label="Cache hit per day" />);
    expect(heights(container)).toEqual([45, 3]);
    rerender(<Sparkline fluid height={48} fromZero values={[0.47, 0.49]} aria-label="Cache hit per day" />);
    const [first = 0, last = 0] = heights(container);
    expect(last).toBe(3);
    expect(first - last).toBeLessThan(3);
  });

  it("draws a quiet line, not a coloured trend, when every value is zero", () => {
    const { rerender, container } = render(<Sparkline values={[0, 0, 0]} aria-label="Requests per day" />);
    expect(screen.getByRole("img", { name: "Requests per day" })).toBeInTheDocument();
    expect(container.querySelector("line")).toHaveAttribute("stroke", "var(--k-line-strong)");
    expect(container.querySelector("path")).toBeNull();
    rerender(<Sparkline values={[2, 2, 2]} aria-label="Requests per day" />);
    expect(container.querySelector("path")).not.toBeNull();
  });

  it("is read value by value with the arrow keys, Home and End once it has labels", () => {
    render(
      <Sparkline values={[3, 5, Number.NaN, 4]} labels={DAYS} seriesLabel="Requests" formatValue={(v) => `${v} req`} fluid aria-label="Requests per day" />,
    );
    const group = screen.getByRole("group", { name: "Requests per day" });
    act(() => group.focus());
    expect(live(group)).toHaveTextContent("Thu: 4 req");
    fireEvent.keyDown(group, { key: "ArrowLeft" });
    expect(live(group)).toHaveTextContent("Wed: –");
    expect(group.querySelector("[data-crosshair]")).not.toBeNull();
    fireEvent.keyDown(group, { key: "Home" });
    expect(live(group)).toHaveTextContent("Mon: 3 req");
    expect(group.querySelector("[data-crosshair]")).not.toBeNull();
    fireEvent.keyDown(group, { key: "ArrowLeft" });
    expect(live(group)).toHaveTextContent("Mon: 3 req");
    fireEvent.keyDown(group, { key: "End" });
    expect(live(group)).toHaveTextContent("Thu: 4 req");
    fireEvent.keyDown(group, { key: "a" });
    expect(live(group)).toHaveTextContent("Thu: 4 req");
    fireEvent.keyDown(group, { key: "Escape" });
    expect(live(group)).toHaveTextContent("");
  });

  it("follows the pointer and forgets the value when the pointer or focus leaves", () => {
    render(<Sparkline values={[3, 5, 6, 4]} labels={DAYS} aria-label="Requests per day" />);
    const group = screen.getByRole("group", { name: "Requests per day" });
    vi.spyOn(group, "getBoundingClientRect").mockReturnValue({
      left: 0,
      width: 300,
      top: 0,
      height: 24,
      right: 300,
      bottom: 24,
      x: 0,
      y: 0,
      toJSON: () => ({}),
    });
    fireEvent.pointerMove(group, { clientX: 100 });
    expect(live(group)).toHaveTextContent("Tue: 5");
    fireEvent.pointerLeave(group);
    expect(live(group)).toHaveTextContent("");
    fireEvent.pointerMove(group, { clientX: 900 });
    expect(live(group)).toHaveTextContent("Thu: 4");
    fireEvent.pointerLeave(group);
    fireEvent.keyDown(group, { key: "Home" });
    expect(live(group)).toHaveTextContent("Mon: 3");
    fireEvent.blur(group);
    expect(live(group)).toHaveTextContent("");
  });

  it("draws the way to a day still counting dashed, and says so", () => {
    const { container, rerender } = render(<Sparkline values={[3, 5, 1]} partial={{ ongoing: true }} labels={DAYS} aria-label="Requests per day" />);
    const whole = container.querySelector("[data-line]")!.getAttribute("d")!;
    const rest = container.querySelector("[data-partial]")!;
    expect(rest).toHaveAttribute("stroke-dasharray");
    expect(whole.match(/C/g)).toHaveLength(1);
    expect(rest.getAttribute("d")!.startsWith(`M${whole.split(",").slice(-2).join(",")}C`)).toBe(true);
    const group = screen.getByRole("group", { name: "Requests per day" });
    fireEvent.keyDown(group, { key: "End" });
    expect(live(group)).toHaveTextContent("Wed, so far: 1");
    fireEvent.keyDown(group, { key: "ArrowLeft" });
    expect(live(group)).toHaveTextContent("Tue: 5");
    rerender(<Sparkline values={[3, 5, 1]} partial={{ last: true }} labels={DAYS} aria-label="Requests per day" />);
    fireEvent.keyDown(group, { key: "End" });
    expect(live(group)).toHaveTextContent("Wed, partial: 1");
    rerender(<Sparkline values={[3, 5]} partial={{ ongoing: true }} labels={DAYS} aria-label="Requests per day" />);
    expect(container.querySelector("[data-line]")!.getAttribute("d")).not.toContain("L");
    expect(container.querySelector("[data-partial]")!.getAttribute("d")).toContain("L");
  });

  it("leaves yesterday whole where today has no value, and a gap a gap", () => {
    const { container, rerender } = render(<Sparkline values={[3, 5, Number.NaN]} partial={{ ongoing: true }} aria-label="Error rate per day" />);
    expect(container.querySelector("[data-partial]")).toBeNull();
    rerender(<Sparkline values={[3, Number.NaN, 5]} partial={{ ongoing: true }} aria-label="Error rate per day" />);
    expect(container.querySelector("[data-partial]")).toBeNull();
    expect(container.querySelector("[data-line]")!.getAttribute("d")!.match(/M/g)).toHaveLength(2);
  });

  it("may stand in a sentence: nothing in it breaks a paragraph", () => {
    const complaints = vi.spyOn(console, "error").mockImplementation(() => {});
    render(
      <p>
        Requests <Sparkline values={[3, 5, 4, 6]} labels={DAYS} aria-label="Requests per day" />
      </p>,
    );
    expect(complaints).not.toHaveBeenCalled();
    complaints.mockRestore();
  });

  it("is a line alone in a row, and has a fill where it stands higher", () => {
    const { container, rerender } = render(<Sparkline fluid values={[3, 5, 4]} aria-label="Requests per day" />);
    expect(container.querySelector("[data-area]")).toBeNull();
    rerender(<Sparkline fluid height={48} values={[3, 5, 4]} aria-label="Requests per day" />);
    expect(container.querySelector("[data-area]")).not.toBeNull();
  });

  it("says a value in one line, and what it is where `seriesLabel` gives it a name", () => {
    const { rerender } = render(<Sparkline fluid values={[3, 5]} labels={DAYS} formatValue={(v) => `$${v}`} aria-label="Spend so far, day by day" />);
    fireEvent.keyDown(screen.getByRole("group"), { key: "End" });
    expect(screen.getByRole("presentation", { hidden: true })).toHaveTextContent(/^Tue\$5$/);
    rerender(<Sparkline fluid values={[3, 5]} labels={DAYS} seriesLabel="Spend" formatValue={(v) => `$${v}`} aria-label="Spend so far, day by day" />);
    expect(screen.getByRole("presentation", { hidden: true })).toHaveTextContent(/^TueSpend\$5$/);
  });

  it("says a value over the line, under it where a list cuts off what reaches out, and never past the window's edge", () => {
    let top = 200;
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(120);
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(40);
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(80);
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(24);
    Object.defineProperty(HTMLElement.prototype, "offsetParent", {
      configurable: true,
      get(this: HTMLElement) {
        return this.parentElement;
      },
    });
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      return DOMRect.fromRect(this.getAttribute("role") === "group" ? { x: 10, y: top, width: 80, height: 24 } : { x: 0, y: 180, width: 400, height: 300 });
    });
    const at = () => screen.getByRole("presentation", { hidden: true }).style;
    const { rerender } = render(<Sparkline values={[3, 5]} labels={DAYS} aria-label="Requests per day" />);
    fireEvent.keyDown(screen.getByRole("group"), { key: "End" });
    expect([at().top, at().left]).toEqual(["-48px", "-2px"]);
    rerender(
      <div style={{ overflowY: "auto" }}>
        <Sparkline values={[3, 5]} labels={DAYS} aria-label="Requests per day" />
      </div>,
    );
    fireEvent.keyDown(screen.getByRole("group"), { key: "End" });
    expect(at().top).toBe("32px");
    top = 400;
    fireEvent.keyDown(screen.getByRole("group"), { key: "Home" });
    expect(at().top).toBe("-48px");
    Reflect.deleteProperty(HTMLElement.prototype, "offsetParent");
  });

  it("has nothing to point at and no stop for the keyboard while it has no values", () => {
    render(<Sparkline fluid values={[]} labels={[]} aria-label="Requests per day" />);
    const group = screen.getByRole("group", { name: "Requests per day" });
    expect(group).toHaveAttribute("tabindex", "-1");
    fireEvent.pointerMove(group, { clientX: 40 });
    expect(live(group)).toHaveTextContent("");
  });

  it("picks the first value when it has no width to measure", () => {
    render(<Sparkline values={[3, 5]} labels={["Mon"]} aria-label="Requests per day" />);
    const group = screen.getByRole("group", { name: "Requests per day" });
    fireEvent.pointerMove(group, { clientX: 40 });
    expect(live(group)).toHaveTextContent("Mon: 3");
    fireEvent.pointerLeave(group);
    fireEvent.keyDown(group, { key: "End" });
    expect(live(group)).toHaveTextContent(": 5");
  });
});
