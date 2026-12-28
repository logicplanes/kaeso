import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { GutterContent, InsetContent, RaisedContent } from "../../utils/inset.js";
import { Empty } from "./empty.js";
import { cardRow, ghostAround, ghostOpacity } from "./ghost.js";
import { icons } from "../../icons/vocabulary.js";

describe("Empty", () => {
  it("titles a page, a sheet and a chart's room with a heading, and says a line as text", () => {
    const { rerender } = render(<Empty title="No keys yet" description="Create a key to send requests." />);
    expect(screen.getByRole("heading", { level: 2, name: "No keys yet" })).toBeInTheDocument();
    rerender(<Empty size="md" title="No keys yet" />);
    expect(screen.getByRole("heading", { level: 2, name: "No keys yet" })).toBeInTheDocument();
    rerender(<Empty size="sm" title="No requests yet" />);
    expect(screen.getByRole("heading", { level: 2, name: "No requests yet" })).toBeInTheDocument();
    rerender(<Empty size="compact" title="No rows" />);
    expect(screen.queryByRole("heading")).toBeNull();
    expect(screen.getByText("No rows")).toHaveClass("text-body", "text-fg-secondary");
  });

  it("centres a page, a sheet and a chart's room, and fills a page's or a sheet's room so it sits two fifths of the way down", () => {
    const { container, rerender } = render(<Empty title="No keys yet" />);
    const box = () => container.firstElementChild!;
    expect(box()).toHaveClass("items-center", "text-center", "optical-centre", "min-h-full");
    rerender(<Empty size="md" title="No members" />);
    expect(box()).toHaveClass("items-center", "text-center", "min-h-full");
    rerender(<Empty size="sm" title="No requests yet" />);
    expect(box()).toHaveClass("items-center", "text-center");
    expect(box()).not.toHaveClass("min-h-full");
  });

  it("says it in one line on the text's edge in a section, with what is about the line at its end", () => {
    const { container, rerender } = render(
      <GutterContent>
        <Empty size="compact" title="No requests match" description="Try a wider time range." actions={<button type="button">Clear filters</button>} />
      </GutterContent>,
    );
    const box = () => container.firstElementChild!;
    expect(box()).not.toHaveClass("text-center");
    expect(screen.getByText("No requests match"), "it leads the sentence under it").toHaveClass("text-fg");
    expect(box().className).not.toMatch(/\bpx-|shadow/);
    expect(box().lastElementChild).toContainElement(screen.getByRole("button", { name: "Clear filters" }));
    expect(box().lastElementChild).toHaveAttribute("data-line-end");
    rerender(
      <RaisedContent>
        <Empty size="compact" title="No models yet" />
      </RaisedContent>,
    );
    expect(box().className).not.toMatch(/\bpx-|shadow/);
    rerender(<Empty size="compact" title="No models yet" />);
    expect(box()).toHaveClass("px-gutter");
  });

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

  it("breaks a word longer than its room at every size, so a long search never widens the page", () => {
    const { rerender } = render(<Empty title={`No keys match “${"x".repeat(90)}”`} />);
    expect(screen.getByRole("heading").parentElement).toHaveClass("max-w-400", "wrap-anywhere");
    rerender(<Empty size="compact" title={`No keys match “${"x".repeat(90)}”`} />);
    expect(screen.getByText(/No keys match/).parentElement).toHaveClass("min-w-0", "wrap-anywhere");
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
    rerender(<Empty size="compact" tone="error" title="Couldn't load the versions" />);
    expect(screen.getByRole("alert")).toHaveTextContent("Couldn't load the versions");
    expect(screen.getByText("Couldn't load the versions")).toHaveClass("text-fg");
    rerender(<Empty icon={icons.key} title="No keys yet" />);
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
    expect([0, 1, 2, 3].map(ghostOpacity)).toEqual([1, 1, 2 / 3, 1 / 3]);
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
