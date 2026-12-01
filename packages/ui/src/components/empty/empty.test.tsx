import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { GutterContent, InsetContent } from "../../utils/inset.js";
import { Empty } from "./empty.js";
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

  it("hangs a page's and a section's empty state from the edge, and centers a row's", () => {
    const { container, rerender } = render(<Empty title="No keys yet" />);
    expect(container.firstElementChild).toHaveClass("items-start", "text-start");
    rerender(<Empty size="md" title="No members" />);
    expect(container.firstElementChild).toHaveClass("items-start", "text-start");
    rerender(<Empty size="sm" title="No requests yet" />);
    expect(container.firstElementChild).toHaveClass("items-start", "text-start");
    rerender(<Empty size="compact" title="No rows" />);
    expect(container.firstElementChild).toHaveClass("items-center", "text-center");
  });

  it("shows the place's icon in a quiet tile on pages and sections, hidden from assistive technology, and never in a card or a row", () => {
    const { container, rerender } = render(<Empty icon={icons.key} title="No keys yet" />);
    const tile = () => container.querySelector("span[aria-hidden] svg");
    expect(tile()).not.toBeNull();
    rerender(<Empty size="md" icon={icons.key} title="No keys yet" />);
    expect(tile()).not.toBeNull();
    rerender(<Empty size="sm" icon={icons.key} title="No keys yet" />);
    expect(tile()).toBeNull();
    rerender(<Empty size="compact" icon={icons.key} title="No keys yet" />);
    expect(tile()).toBeNull();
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
    expect(container.querySelector("span[aria-hidden]")).toHaveClass("text-fg-secondary");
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
