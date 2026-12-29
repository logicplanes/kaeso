import { describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import userEvent from "@testing-library/user-event";
import { Button } from "./button.js";
import { SwapText } from "../swap-text/swap-text.js";
import { icons } from "../../icons/vocabulary.js";

describe("Button", () => {
  it("says it opens a new tab when it does, as Link does, and only then", () => {
    render(
      <>
        <Button href="https://docs.example.com">Docs</Button>
        <Button href="https://docs.example.com" target="_self">
          Here
        </Button>
        <Button href="/settings">Settings</Button>
        <Button href="/report.pdf" target="_blank">
          Report
        </Button>
      </>,
    );
    expect(screen.getByRole("link", { name: "Docs (opens in a new tab)" })).toHaveAttribute("target", "_blank");
    expect(screen.getByRole("link", { name: "Here" })).toHaveAttribute("target", "_self");
    expect(screen.getByRole("link", { name: "Settings" })).not.toHaveAttribute("target");
    expect(screen.getByRole("link", { name: "Report (opens in a new tab)" })).toHaveAttribute("target", "_blank");
  });
  it("keeps focus when it becomes disabled while focused, and disables natively once focus leaves", async () => {
    const onClick = vi.fn();
    const { rerender } = render(
      <>
        <Button onClick={onClick}>Stop</Button>
        <Button>Next</Button>
      </>,
    );
    const stop = screen.getByRole("button", { name: "Stop" });
    stop.focus();
    rerender(
      <>
        <Button onClick={onClick} disabled>
          Stop
        </Button>
        <Button>Next</Button>
      </>,
    );
    expect(document.activeElement).toBe(stop);
    expect(stop).toHaveAttribute("aria-disabled", "true");
    expect(stop).not.toBeDisabled();
    await userEvent.keyboard("{Enter}");
    expect(onClick).not.toHaveBeenCalled();
    await userEvent.tab();
    expect(screen.getByRole("button", { name: "Stop" })).toBeDisabled();
  });
  it("keeps focus when it becomes disabled with a reason while focused", () => {
    const { rerender } = render(<Button>Add column</Button>);
    const add = screen.getByRole("button", { name: "Add column" });
    add.focus();
    rerender(
      <Button disabled disabledReason="A table holds at most 12 columns">
        Add column
      </Button>,
    );
    expect(document.activeElement).toBe(add);
    expect(screen.getByRole("button", { name: "Add column" })).toBe(add);
    expect(add).toHaveAttribute("aria-description", "A table holds at most 12 columns");
    rerender(<Button>Add column</Button>);
    expect(document.activeElement).toBe(add);
  });

  it("keeps focus when its label starts and stops being cut off", async () => {
    // Reports its elements, as a browser does: the tooltip may open before the label fits again, and what places it reads them.
    const observers = new Map<object, { report: ResizeObserverCallback; targets: Set<Element> }>();
    vi.stubGlobal(
      "ResizeObserver",
      class {
        private readonly targets = new Set<Element>();
        constructor(report: ResizeObserverCallback) {
          observers.set(this, { report, targets: this.targets });
        }
        observe(el: Element) {
          this.targets.add(el);
        }
        unobserve(el: Element) {
          this.targets.delete(el);
        }
        disconnect() {
          this.targets.clear();
        }
      },
    );
    const frames: FrameRequestCallback[] = [];
    vi.stubGlobal("requestAnimationFrame", (run: FrameRequestCallback) => frames.push(run));
    let scrollWidth = 120;
    const width = vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockImplementation(() => scrollWidth);
    const client = vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(120);
    render(<Button>Read the gateway setup guide</Button>);
    const button = screen.getByRole("button", { name: "Read the gateway setup guide" });
    button.focus();
    const resize = (next: number) => {
      scrollWidth = next;
      act(() => {
        for (const [observer, { report, targets }] of observers)
          if (targets.size)
            report(
              [...targets].map((target) => ({ target, contentRect: target.getBoundingClientRect() }) as ResizeObserverEntry),
              observer as ResizeObserver,
            );
        for (const run of frames.splice(0)) run(0);
      });
    };
    resize(240);
    await act(() => lazyModulesSettled());
    expect(document.activeElement).toBe(button);
    expect(button).toHaveAttribute("data-base-ui-tooltip-trigger");
    resize(120);
    expect(document.activeElement).toBe(button);
    expect(button).not.toHaveAttribute("data-base-ui-tooltip-trigger");
    width.mockRestore();
    client.mockRestore();
    vi.unstubAllGlobals();
  });

  it("is a pill button that calls onClick", async () => {
    const onClick = vi.fn();
    render(<Button onClick={onClick}>Create key</Button>);
    await userEvent.click(screen.getByRole("button", { name: "Create key" }));
    expect(onClick).toHaveBeenCalledOnce();
    expect(screen.getByRole("button").className).toContain("rounded-pill");
  });
  it("loading keeps the button enabled-looking but inert, and marks it busy", async () => {
    const onClick = vi.fn();
    render(
      <Button loading onClick={onClick}>
        Save
      </Button>,
    );
    const b = screen.getByRole("button");
    expect(b).toHaveAttribute("data-loading");
    expect(b).toHaveAttribute("aria-busy", "true");
    await userEvent.click(b);
    expect(onClick).not.toHaveBeenCalled();
  });
  it("pulls a ghost button's padding past a settings row's edge, so its label lines up with outlined buttons", () => {
    render(
      <>
        <Button variant="ghost" size="sm">
          End session
        </Button>
        <Button variant="quiet" size="md">
          Show
        </Button>
        <Button variant="ghost" size="sm" icon={icons.more} aria-label="More" />
      </>,
    );
    expect(screen.getByRole("button", { name: "End session" })).toHaveClass("material-ghost", "px-12", "ghost-end:-mr-12", "ghost-start:-ml-12");
    expect(screen.getByRole("button", { name: "Show" })).toHaveClass("material-ghost", "px-16", "ghost-end:-mr-16", "ghost-start:-ml-16");
    const circle = screen.getByRole("button", { name: "More" });
    expect(circle).toHaveClass("ghost-end:-mr-8", "ghost-start:-ml-8");
    expect(circle).not.toHaveClass("ghost-end:-mr-12");
  });
  it("keeps the word of a full-width button while it works, and puts the spinner in the word's place where there is no room", () => {
    vi.useFakeTimers();
    render(
      <>
        <Button loading fullWidth>
          Sign in
        </Button>
        <Button loading>Save</Button>
      </>,
    );
    act(() => vi.advanceTimersByTime(400));
    const wide = screen.getByRole("button", { name: "Sign in" });
    expect(wide.querySelector(".k-spinner")).not.toBeNull();
    expect(screen.getByText("Sign in")).not.toHaveClass("opacity-0");
    expect(screen.getByRole("button", { name: "Save" }).querySelector(".k-spinner")).not.toBeNull();
    expect(screen.getByText("Save")).toHaveClass("opacity-0");
    vi.useRealTimers();
  });
  it("is busy and names its shortcut as a download too, and opens no tab for one", async () => {
    const onClick = vi.fn((e: React.MouseEvent) => e.preventDefault());
    const { rerender } = render(
      <Button href="https://files.example.com/usage.csv" download="usage.csv" shortcut={["mod", "s"]} loading onClick={onClick}>
        Save
      </Button>,
    );
    const link = screen.getByRole("link", { name: "Save" });
    expect(link).toHaveAttribute("download", "usage.csv");
    expect(link).toHaveAttribute("aria-busy", "true");
    expect(link).toHaveAttribute("aria-keyshortcuts", "Meta+S Control+S");
    expect(link).not.toHaveAttribute("target");
    await userEvent.click(link);
    expect(onClick).not.toHaveBeenCalled();
    rerender(
      <Button href="https://files.example.com/usage.csv" download="usage.csv" onClick={onClick}>
        Save
      </Button>,
    );
    await userEvent.click(screen.getByRole("link", { name: "Save" }));
    expect(onClick).toHaveBeenCalledOnce();
  });
  it("reserves the width of every label it can show", () => {
    const { container } = render(<Button reserveLabels={["Copied"]}>Copy page</Button>);
    expect(container.textContent).toContain("Copied");
  });
});

describe("SwapText", () => {
  it("renders the visible label once for assistive technology and reserves the others hidden", () => {
    render(<SwapText reserve={["Copied"]}>Copy</SwapText>);
    expect(screen.getByText("Copy")).toBeVisible();
    expect(screen.getByText("Copied")).toHaveAttribute("aria-hidden", "true");
  });

  it("reads out why a soft-disabled button is unavailable", () => {
    render(
      <Button disabled disabledReason="Ask an owner to add models">
        Add model
      </Button>,
    );
    const button = screen.getByRole("button", { name: "Add model" });
    expect(button).toHaveAttribute("aria-disabled", "true");
    expect(button).toHaveAttribute("aria-description", "Ask an owner to add models");
  });

  it("keeps the shortcut out of the name, so the name is the visible label, and announces it as its key shortcut", () => {
    render(
      <>
        <Button shortcut={["mod", "k"]}>Search</Button>
        <Button shortcut={["shift", "enter"]}>Send</Button>
        <Button shortcut={[["g"], ["l"]]}>Logs</Button>
        <Button shortcut={["Escape"]}>Close</Button>
      </>,
    );
    expect(screen.getByRole("button", { name: "Close" })).toHaveAttribute("aria-keyshortcuts", "Escape");
    expect(screen.getByRole("button", { name: "Search" })).toHaveAttribute("aria-keyshortcuts", "Meta+K Control+K");
    expect(screen.getByRole("button", { name: "Send" })).toHaveAttribute("aria-keyshortcuts", "Shift+Enter");
    expect(screen.getByRole("button", { name: "Logs" })).not.toHaveAttribute("aria-keyshortcuts");
  });

  it("gives its keys no color of their own, so they pale with the label when it is off", () => {
    for (const variant of ["primary", "secondary", "danger"] as const) {
      const { container, unmount } = render(
        <Button variant={variant} disabled shortcut={["k"]}>
          Search
        </Button>,
      );
      expect(container.querySelector("kbd")?.className).not.toMatch(/text-(?:fg|on)-/);
      unmount();
    }
  });

  it("shows a cut label whole in a tooltip", async () => {
    const width = vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(240);
    const client = vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(120);
    render(<Button>Read the gateway setup guide</Button>);
    await act(() => lazyModulesSettled());
    const trigger = screen.getByRole("button", { name: "Read the gateway setup guide" });
    expect(trigger).toHaveAttribute("data-base-ui-tooltip-trigger");
    await userEvent.tab();
    expect(trigger).toHaveFocus();
    await waitFor(() => expect([...document.querySelectorAll("[data-side]")].some((el) => el.textContent === "Read the gateway setup guide")).toBe(true));
    width.mockRestore();
    client.mockRestore();
  });

  it("scales to 0.96 when pressed unless it is static, which only darkens", () => {
    render(
      <>
        <Button>Create key</Button>
        <Button static variant="secondary">
          Load more
        </Button>
        <Button icon={icons.copy} aria-label="Copy key" static />
      </>,
    );
    expect(screen.getByRole("button", { name: "Create key" })).not.toHaveAttribute("data-static");
    expect(screen.getByRole("button", { name: "Load more" })).toHaveAttribute("data-static", "");
    expect(screen.getByRole("button", { name: "Copy key" })).toHaveAttribute("data-static", "");
  });

  it("is as high as the buttons at a layer's foot where it fills the width of one on a phone, and nowhere else", () => {
    render(
      <>
        <Button fullWidth>Add to Grok Build</Button>
        <Button>Close</Button>
      </>,
    );
    expect(screen.getByRole("button", { name: "Add to Grok Build" })).toHaveClass("w-full", "h-36", "foot:in-data-phone-layer:min-h-48");
    expect(screen.getByRole("button", { name: "Close" })).not.toHaveClass("foot:in-data-phone-layer:min-h-48");
  });

  it("matches the sentence it stands in as a link, and has letters of its own only with a size", () => {
    render(
      <p>
        <Button variant="link">Use another email</Button>
        <Button variant="link" size="sm">
          Create the first key
        </Button>
      </p>,
    );
    const inSentence = screen.getByRole("button", { name: "Use another email" });
    expect(inSentence).toHaveClass("text-inherit", "underline", "tap-target");
    expect(inSentence).not.toHaveClass("text-body");
    expect(inSentence).not.toHaveClass("font-medium");
    expect(screen.getByRole("button", { name: "Create the first key" })).toHaveClass("text-body", "font-medium", "text-fg");
  });

  it("gives the count of a filled button the color of its words, so that it is as grey as they are when the button is off", () => {
    render(
      <>
        <Button variant="primary" count={3} disabled>
          Add models
        </Button>
        <Button count={3}>Filters</Button>
      </>,
    );
    const [filled, plain] = screen.getAllByText("3");
    expect(filled).toHaveClass("bg-current/15");
    expect(filled).not.toHaveClass("text-on-ink");
    expect(plain).toHaveClass("text-fg-secondary");
  });
});
