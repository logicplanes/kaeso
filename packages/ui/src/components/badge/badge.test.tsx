import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Badge } from "./badge.js";

describe("Badge", () => {
  it("shows its words in one line and keeps them inside a narrow cell", () => {
    render(<Badge tone="success">Active</Badge>);
    expect(screen.getByText("Active")).toHaveClass("truncate", "max-w-full", "min-w-0", "rounded-code", "text-success-text");
  });
  it("carries its tone in the word itself, with no dot or mark beside it", () => {
    render(<Badge tone="danger">Revoked</Badge>);
    expect(screen.getByText("Revoked")).toHaveClass("bg-danger-tint", "text-danger-text");
    expect(screen.getByText("Revoked").className).not.toMatch(/before:/);
  });
  it("lets a cut label be read in full: it takes focus and names itself in a tooltip", () => {
    // Without an observer, cut-off text measures itself as it mounts (text/truncated.test.tsx covers the observer).
    vi.stubGlobal("ResizeObserver", undefined);
    const spy = vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(200);
    render(<Badge>Platform administrator</Badge>);
    expect(screen.getByText("Platform administrator")).toHaveAttribute("tabindex", "0");
    spy.mockRestore();
    vi.unstubAllGlobals();
  });
  it("keeps its words whole in a short row, unless it is marked to give way first", () => {
    render(
      <>
        <Badge>Member</Badge>
        <Badge shrink>Checkout assistant · Developer with production keys</Badge>
      </>,
    );
    expect(screen.getByText("Member")).toHaveClass("shrink-0");
    expect(screen.getByText("Member")).not.toHaveAttribute("data-badge-shrink");
    const long = screen.getByText("Checkout assistant · Developer with production keys");
    expect(long).toHaveClass("shrink", "truncate");
    expect(long).not.toHaveClass("shrink-0");
    expect(long).toHaveAttribute("data-badge-shrink");
  });
  it("keeps an outline in forced colours, where its fill disappears", () => {
    render(<Badge>Owner</Badge>);
    expect(screen.getByText("Owner").closest("span.rounded-code")).toHaveClass("forced-colors:outline");
  });
});

describe("Badge with a hint", () => {
  it("is a stop for the keyboard that shows its reason, and screen readers hear it after the word", async () => {
    render(<Badge hint="Refuses requests once it is used up.">Hard</Badge>);
    const badge = screen.getByText("Hard");
    expect(badge).toHaveAccessibleDescription("Refuses requests once it is used up.");
    await userEvent.tab();
    expect(badge).toHaveFocus();
    expect(await screen.findByRole("tooltip")).toHaveTextContent("Refuses requests once it is used up.");
  });
  it("draws its ring inside itself, where a row's cell can't cut it off", () => {
    render(<Badge hint="Refuses requests once it is used up.">Hard</Badge>);
    expect(screen.getByText("Hard")).toHaveClass("focus-ring-inset");
    expect(screen.getByText("Hard")).not.toHaveClass("focus-ring");
  });
  it("says its whole word before the reason where it is cut off, in one tooltip", async () => {
    vi.stubGlobal("ResizeObserver", undefined);
    const spy = vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(200);
    render(<Badge hint="Kaeso has one of its own.">Replaces Example AI</Badge>);
    await userEvent.tab();
    expect(await screen.findByRole("tooltip")).toHaveTextContent("Replaces Example AI · Kaeso has one of its own.");
    expect(screen.getAllByRole("tooltip")).toHaveLength(1);
    spy.mockRestore();
    vi.unstubAllGlobals();
  });
  it("is no stop without one", async () => {
    render(<Badge>Custom</Badge>);
    await userEvent.tab();
    expect(screen.getByText("Custom")).not.toHaveFocus();
  });
});

describe("Badge figures", () => {
  it("sets a version or a hyphenated word as written, and a count in tabular figures", () => {
    render(
      <>
        <Badge>40.4.3-rc.1 available</Badge>
        <Badge>Pre-release</Badge>
        <Badge>{"+3 projects"}</Badge>
      </>,
    );
    expect(screen.getByText("40.4.3-rc.1 available")).not.toHaveClass("tabular");
    expect(screen.getByText("Pre-release")).not.toHaveClass("tabular");
    expect(screen.getByText("+3 projects")).toHaveClass("tabular");
  });
});
