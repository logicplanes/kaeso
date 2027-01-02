import { describe, expect, it, onTestFinished, vi } from "vitest";
import type { ReactNode } from "react";
import { render, screen } from "@testing-library/react";
import { InsetContent } from "@logicplanes/taso/utils";
import { Empty } from "@logicplanes/taso/empty";
import { cardRow, pageMessage, tableMessage } from "./place.js";
import { icons } from "../../icons/vocabulary.js";

describe("Empty", () => {
  it("lies in a card of its own in a settings column, and in a list's card is that card's one row, whatever size it was given", () => {
    const { container, rerender } = render(
      <InsetContent>
        <Empty size="compact" title="No deletions yet" />
      </InsetContent>,
    );
    expect(container.firstElementChild).toHaveClass("rounded-group", "bg-raised", "shadow-xs", "min-h-48", "px-20");
    rerender(<InsetContent>{cardRow(<Empty icon={icons.key} title="No webhooks yet" description="Add one to post budget alerts." />)}</InsetContent>);
    expect(container.firstElementChild).toHaveClass("min-h-48", "px-20");
    expect(container.firstElementChild).not.toHaveClass("shadow-xs");
    expect(screen.queryByRole("heading")).toBeNull();
    expect(container.querySelector("svg")).toBeNull();
    rerender(<InsetContent>{cardRow("No webhooks yet")}</InsetContent>);
    expect(container.firstElementChild).toHaveClass("px-20");
    expect(screen.getByText("No webhooks yet")).toBeInTheDocument();
  });

  it("under a table's head is a size smaller and without an icon", () => {
    const { container } = render(tableMessage(<Empty icon={icons.key} title="No requests in this range" />));
    expect(screen.getByRole("heading", { name: "No requests in this range" })).toHaveClass("text-title-sm");
    expect(container.querySelector("span[aria-hidden]")).toBeNull();
  });

  it("on a page's list has the room that is left under what stands above it at once, and again when something pushes it down", () => {
    const pushed: (() => void)[] = [];
    let above = 60;
    Object.defineProperty(HTMLElement.prototype, "clientHeight", { configurable: true, get: () => 700 });
    vi.stubGlobal("innerHeight", 760);
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      return { top: this.hasAttribute("data-frame-body") ? 40 : 40 + above } as DOMRect;
    });
    onTestFinished(() => {
      Reflect.deleteProperty(HTMLElement.prototype, "clientHeight");
      vi.restoreAllMocks();
      vi.unstubAllGlobals();
    });
    const page = (message: ReactNode) => (
      <div data-frame-body="">
        <p>A notice</p>
        {pageMessage(message)}
      </div>
    );
    const room = () => document.querySelector<HTMLElement>("[data-frame-body] > div")!.style.minHeight;
    render(page("No keys yet")).unmount();
    vi.stubGlobal(
      "IntersectionObserver",
      class {
        constructor(private readonly look: () => void) {}
        observe = () => void pushed.push(this.look);
        disconnect = () => undefined;
      },
    );
    const { unmount } = render(page("No keys yet"));
    expect(room()).toBe("calc(100dvh - 144px)");
    above = 100;
    pushed.forEach((look) => look());
    expect(room()).toBe("calc(100dvh - 184px)");
    unmount();
    render(page(<Empty size="card" title="No keys yet" />));
    expect(room(), "a card is as tall as it is").toBe("");
  });
});
