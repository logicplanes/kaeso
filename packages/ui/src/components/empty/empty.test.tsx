import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { GutterContent, InsetContent } from "../../utils/inset.js";
import { Empty } from "./empty.js";
import { ghostAround, ghostOpacity } from "./ghost.js";
import { icons } from "../../icons/vocabulary.js";

describe("Empty", () => {
  it("titles an empty state with a heading at every size", () => {
    const { rerender } = render(<Empty title="No keys yet" description="Create a key to send requests." />);
    expect(screen.getByRole("heading", { level: 2, name: "No keys yet" })).toBeInTheDocument();
    rerender(<Empty size="md" title="No keys yet" />);
    expect(screen.getByRole("heading", { level: 2, name: "No keys yet" })).toBeInTheDocument();
    rerender(<Empty size="compact" title="No rows" />);
    expect(screen.getByRole("heading", { level: 2, name: "No rows" })).toBeInTheDocument();
  });

  it("centres every size, and fills a page's or a sheet's room so it sits two fifths of the way down", () => {
    const { container, rerender } = render(<Empty title="No keys yet" />);
    const box = () => container.firstElementChild!;
    expect(box()).toHaveClass("items-center", "text-center", "optical-centre", "min-h-full");
    rerender(<Empty size="md" title="No members" />);
    expect(box()).toHaveClass("items-center", "text-center", "min-h-full");
    rerender(<Empty size="sm" title="No requests yet" />);
    expect(box()).toHaveClass("items-center", "text-center");
    expect(box()).not.toHaveClass("min-h-full");
    rerender(<Empty size="compact" title="No rows" />);
    expect(box()).toHaveClass("items-center", "text-center");
  });

  it("shows the place's icon small and without a tile on pages and sections, hidden from assistive technology, and never in a card or a row", () => {
    const { container, rerender } = render(<Empty icon={icons.key} title="No keys yet" />);
    const mark = () => container.querySelector("span[aria-hidden]");
    expect(mark()?.querySelector("svg")).toHaveClass("size-24");
    expect(mark()).not.toHaveClass("bg-fill-1");
    expect(mark()).toHaveClass("text-fg-tertiary");
    rerender(<Empty size="md" icon={icons.key} title="No keys yet" />);
    expect(mark()?.querySelector("svg")).toHaveClass("size-20");
    rerender(<Empty size="sm" icon={icons.key} title="No keys yet" />);
    expect(mark()).toBeNull();
    rerender(<Empty size="compact" icon={icons.key} title="No keys yet" />);
    expect(mark()).toBeNull();
  });

  it("announces an error as an alert and colours only its icon", () => {
    const { container, rerender } = render(
      <Empty tone="error" icon={icons.warning} title="Couldn't load the keys" description="The gateway didn't answer in time." />,
    );
    expect(screen.getByRole("alert")).toHaveTextContent("Couldn't load the keys");
    expect(container.querySelector("span[aria-hidden]")).toHaveClass("text-danger-text");
    expect(screen.getByRole("heading", { name: "Couldn't load the keys" })).toHaveClass("text-fg");
    rerender(<Empty icon={icons.key} title="No keys yet" />);
    expect(screen.queryByRole("alert")).toBeNull();
    expect(container.querySelector("span[aria-hidden]")).toHaveClass("text-fg-tertiary");
  });

  it("between a list's faint rows keeps a section's size and no icon, whatever size it was given", () => {
    const { container } = render(
      ghostAround(
        [<div key="a" aria-hidden />, <div key="b" aria-hidden />, <div key="c" aria-hidden />],
        <Empty icon={icons.key} title="No keys yet" description="Apps send a key with every request." />,
      ),
    );
    expect(screen.getByRole("heading", { name: "No keys yet" })).toHaveClass("text-title-sm");
    expect(container.querySelector("span[aria-hidden]")).toBeNull();
    expect(screen.getByRole("heading", { name: "No keys yet" }).closest(".py-24")).not.toBeNull();
    expect(screen.getByRole("heading", { name: "No keys yet" }).closest(".min-h-full")).toBeNull();
    const children = [...container.children];
    expect(children.map((c) => c.hasAttribute("aria-hidden"))).toEqual([true, true, false, true]);
  });

  it("fades the faint rows under the message and draws the two above it as they are", () => {
    expect([0, 1, 2, 5, 9].map((i) => ghostOpacity(i, 10))).toEqual([1, 1, 8 / 9, 5 / 9, 1 / 9]);
  });

  it("sets a page's title in the empty-state size, not a page title's", () => {
    const { rerender } = render(<Empty title="No tools yet" />);
    expect(screen.getByRole("heading", { name: "No tools yet" })).toHaveClass("text-title");
    expect(screen.getByRole("heading", { name: "No tools yet" })).not.toHaveClass("text-title-lg");
    rerender(<Empty size="md" title="No members" />);
    expect(screen.getByRole("heading", { name: "No members" })).toHaveClass("text-title-sm");
    rerender(<Empty size="sm" title="No requests yet" />);
    expect(screen.getByRole("heading", { name: "No requests yet" })).toHaveClass("text-body");
  });

  it("starts on the gutter: its own 24px under a toolbar, the surface's padding on a padded page, 20px in a card", () => {
    const { container, rerender } = render(
      <GutterContent padded={false}>
        <Empty title="No tools yet" />
      </GutterContent>,
    );
    expect(container.firstElementChild).toHaveClass("px-gutter");
    rerender(
      <GutterContent>
        <Empty title="No tools yet" />
      </GutterContent>,
    );
    expect(container.firstElementChild).not.toHaveClass("px-gutter");
    rerender(
      <InsetContent>
        <Empty size="md" title="No members" />
      </InsetContent>,
    );
    expect(container.firstElementChild).toHaveClass("px-20");
    expect(container.firstElementChild).not.toHaveClass("px-gutter");
  });
});
