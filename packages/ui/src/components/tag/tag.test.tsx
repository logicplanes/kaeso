import { afterEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Tag } from "./tag.js";

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const nothing = () => undefined;
const pill = (text: string) => screen.getByText(text).closest(".rounded-pill");

describe("Tag", () => {
  it("keeps a pressable tag and its cross as two separate buttons", async () => {
    const onClick = vi.fn();
    const onRemove = vi.fn();
    const { container } = render(
      <Tag onClick={onClick} pressed onRemove={onRemove} data-force="focus">
        production
      </Tag>,
    );
    const press = screen.getByRole("button", { name: "production" });
    const remove = screen.getByRole("button", { name: "Remove production" });
    expect(press).toHaveAttribute("aria-pressed", "true");
    expect(press).toHaveAttribute("data-force", "focus");
    expect(within(press).queryByRole("button")).toBeNull();
    expect(container.querySelectorAll("button button")).toHaveLength(0);
    await userEvent.click(remove);
    expect(onRemove).toHaveBeenCalledTimes(1);
    expect(onClick).not.toHaveBeenCalled();
    await userEvent.click(press);
    expect(onClick).toHaveBeenCalledTimes(1);
  });

  it("is one button when it only presses, and plain text with a cross otherwise", async () => {
    const onClick = vi.fn();
    const { rerender } = render(<Tag onClick={onClick}>staging</Tag>);
    await userEvent.click(screen.getByRole("button", { name: "staging" }));
    expect(onClick).toHaveBeenCalledTimes(1);
    const onRemove = vi.fn();
    rerender(<Tag onRemove={onRemove}>staging</Tag>);
    expect(screen.getAllByRole("button")).toHaveLength(1);
    await userEvent.click(screen.getByRole("button", { name: "Remove staging" }));
    expect(onRemove).toHaveBeenCalledTimes(1);
  });

  it("gives a finger the cross's own end of the tag, never the name beside it", () => {
    render(<Tag onRemove={nothing}>staging</Tag>);
    const remove = screen.getByRole("button", { name: "Remove staging" });
    expect(remove).toHaveClass("chip-tap", "coarse:w-32");
    expect(remove).not.toHaveClass("tap-target");
  });
});

describe("Tag looks like what it does", () => {
  it("has a ring where it can be pressed or taken away, and a fill where it only stands there", () => {
    render(
      <>
        <Tag onClick={nothing}>checkout</Tag>
        <Tag onRemove={nothing}>lin@example.com</Tag>
        <Tag>invoice.pdf</Tag>
      </>,
    );
    expect(screen.getByRole("button", { name: "checkout" })).toHaveClass("material-secondary");
    expect(pill("lin@example.com")).toHaveClass("shadow-control");
    expect(pill("invoice.pdf")).toHaveClass("bg-fill-2");
    expect(pill("invoice.pdf")).not.toHaveClass("shadow-control");
  });

  it("keeps its ring when it is switched on, so it doesn't seem to shrink, whatever its old variant", () => {
    render(
      <>
        <Tag variant="outline" pressed onClick={nothing}>
          latency
        </Tag>
        <Tag variant="soft" pressed={false} onClick={nothing}>
          cost
        </Tag>
      </>,
    );
    expect(screen.getByRole("button", { name: "latency" })).toHaveClass("material-soft", "bg-fill-2", "shadow-selector");
    const off = screen.getByRole("button", { name: "cost" });
    expect(off).toHaveClass("material-ghost", "shadow-segment");
    expect(off).not.toHaveClass("bg-fill-2");
  });

  it("still takes a variant until the next minor release", () => {
    render(<Tag variant="outline">Stream</Tag>);
    expect(pill("Stream")).toHaveClass("shadow-ring");
  });

  it("names an invalid value with an icon, not by color alone, and says why by keyboard too", async () => {
    render(
      <Tag invalid hint="Not an email address" onRemove={nothing}>
        lin@example
      </Tag>,
    );
    expect(screen.getByRole("img", { name: "Not accepted" })).toBeInTheDocument();
    expect(pill("lin@example")).toHaveClass("ring-invalid");
    await userEvent.tab();
    expect(screen.getByText("lin@example")).toHaveFocus();
    expect(await screen.findByText("Not an email address")).toBeInTheDocument();
  });

  it("says a press's hint on the button itself", async () => {
    render(
      <Tag onClick={nothing} hint="Shows only its requests">
        checkout
      </Tag>,
    );
    expect(screen.getByRole("button", { name: "checkout" })).toHaveAccessibleDescription("Shows only its requests");
    await userEvent.tab();
    expect(await screen.findByText("Shows only its requests")).toBeInTheDocument();
  });

  it("shows a name that is cut off whole when the button has the focus", async () => {
    vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(300);
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(readonly report: ResizeObserverCallback) {}
        observe(target: Element) {
          this.report([{ target, contentRect: target.getBoundingClientRect() } as ResizeObserverEntry], this as unknown as ResizeObserver);
        }
        unobserve() {}
        disconnect() {}
      },
    );
    render(<Tag onClick={nothing}>release-2026-12-canary</Tag>);
    // The answer comes a frame after the text appears.
    await act(() => new Promise((done) => setTimeout(done, 50)));
    await userEvent.tab();
    expect(screen.getByRole("button", { name: "release-2026-12-canary" })).toHaveFocus();
    await waitFor(() => expect(screen.getAllByText("release-2026-12-canary")).toHaveLength(2));
  });
});
