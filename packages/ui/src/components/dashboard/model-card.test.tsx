import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Announcement } from "./model-card.js";

describe("Announcement", () => {
  it("leads with its title, the kind of news under it and never above, then the summary and actions", () => {
    render(
      <Announcement eyebrow="New release" title="Kaeso 40.5.0" description="Search on every list." actions={<button type="button">Read what's new</button>} />,
    );
    const section = screen.getByRole("heading", { name: "Kaeso 40.5.0", level: 2 }).closest("section") as HTMLElement;
    expect(section).toHaveTextContent("Kaeso 40.5.0New releaseSearch on every list.Read what's new");
  });

  it("keeps two lines' room for a one-line summary, sets it in lines of a readable length and cuts it after two, so it is as tall while it loads as after", () => {
    render(<Announcement title="Kaeso 40.5.0" description="Search on every list." />);
    expect(screen.getByText("Search on every list.")).toHaveClass("line-clamp-2", "min-h-40", "max-w-summary");
  });

  it("draws Kaeso's squares in the news's hue beside the words, hidden from assistive technology, and nothing without a hue", () => {
    const { container, rerender } = render(<Announcement title="Kaeso 40.5.0" description="Search on every list." accent={258} />);
    const section = container.querySelector("section")!;
    expect(section.style.getPropertyValue("--k-accent-hue")).toBe("258");
    const art = container.querySelector(".release-accent")!;
    expect(art).toHaveAttribute("aria-hidden", "true");
    expect(art).toHaveClass("hidden", "@cell-lg:block");
    expect(art.querySelectorAll("rect")).toHaveLength(5);
    expect(screen.getByText("Search on every list.").closest(".release-accent")).toBeNull();
    const sizes = [...art.querySelectorAll("rect")].map((r) => Number(r.getAttribute("width")));
    expect(sizes).toEqual([...sizes].sort((a, b) => b - a));
    rerender(<Announcement title="Kaeso 40.5.0" description="Search on every list." />);
    expect(container.querySelector(".release-accent")).toBeNull();
    expect(container.querySelector("section")!.style.getPropertyValue("--k-accent-hue")).toBe("");
  });

  it("is one slim row when quiet: the title, its kind, the action and the close button, without the summary or the accent", async () => {
    const onDismiss = vi.fn();
    const { container } = render(
      <Announcement
        quiet
        eyebrow="Pre-release, running now"
        title="Kaeso 40.5.0-rc.1"
        description="Search on every list."
        actions={<button type="button">Read what's new</button>}
        accent={258}
        onDismiss={onDismiss}
      />,
    );
    const section = screen.getByRole("heading", { name: "Kaeso 40.5.0-rc.1", level: 2 }).closest("section") as HTMLElement;
    expect(section).toHaveTextContent("Kaeso 40.5.0-rc.1Pre-release, running nowRead what's new");
    expect(section).toHaveClass("min-h-44");
    // One line at every width: the kind gives way before the name does.
    expect(screen.getByText("Pre-release, running now")).toHaveClass("truncate");
    expect(screen.getByRole("heading", { name: "Kaeso 40.5.0-rc.1" })).toHaveClass("shrink-0");
    expect(screen.queryByText("Search on every list.")).not.toBeInTheDocument();
    expect(container.querySelector(".release-accent")).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(onDismiss).toHaveBeenCalledOnce();
  });

  it("gives its close button a 32px target, quiet on the surface in both kinds", () => {
    const { rerender } = render(<Announcement title="Kaeso 40.5.0" accent={30} onDismiss={() => {}} />);
    expect(screen.getByRole("button", { name: "Dismiss" })).toHaveClass("size-32", "tap-target", "text-fg-secondary");
    rerender(<Announcement quiet title="Kaeso 40.5.0" onDismiss={() => {}} />);
    expect(screen.getByRole("button", { name: "Dismiss" })).toHaveClass("size-32", "tap-target", "text-fg-secondary");
  });

  it("closes from a button named Dismiss, and has none when it can't be closed", async () => {
    const onDismiss = vi.fn();
    const { rerender } = render(<Announcement title="Kaeso 40.5.0" onDismiss={onDismiss} />);
    await userEvent.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(onDismiss).toHaveBeenCalledOnce();
    rerender(<Announcement title="Kaeso 40.5.0" />);
    expect(screen.queryByRole("button", { name: "Dismiss" })).not.toBeInTheDocument();
  });

  it("keeps the page's mode: its words never take another", () => {
    render(<Announcement title="Kaeso 40.5.0" accent={258} />);
    expect(screen.getByRole("heading", { name: "Kaeso 40.5.0" }).closest("[data-theme]")).toBeNull();
  });

  it("shows only its title when that's all it has", () => {
    render(<Announcement title="Kaeso 40.5.0" />);
    expect((screen.getByRole("heading", { name: "Kaeso 40.5.0" }).closest("section") as HTMLElement).textContent).toBe("Kaeso 40.5.0");
  });
});
