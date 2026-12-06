import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { renderToString } from "react-dom/server";
import { hydrateRoot } from "react-dom/client";
import { swatchInk as inks, swatches } from "@logicplanes/kaeso-tokens";
import { Avatar, initials } from "./avatar.js";
import { SWATCHES, swatchInk } from "./swatches.js";

describe("Avatar", () => {
  let loaded: ReturnType<typeof vi.spyOn> | undefined;
  beforeEach(() => {
    loaded = vi.spyOn(HTMLImageElement.prototype, "naturalWidth", "get").mockReturnValue(64);
  });
  afterEach(() => loaded?.mockRestore());

  it("shows the initials for a picture that failed before the page became interactive", () => {
    loaded?.mockReturnValue(0);
    const avatar = <Avatar name="Ada Okafor" src="https://example.com/missing.png" />;
    const container = document.createElement("div");
    container.innerHTML = renderToString(avatar);
    document.body.append(container);
    let root: ReturnType<typeof hydrateRoot> | undefined;
    act(() => {
      root = hydrateRoot(container, avatar);
    });
    expect(screen.getByRole("img", { name: "Ada Okafor" })).toHaveTextContent("AO");
    act(() => root?.unmount());
    container.remove();
  });

  it("keeps a picture it renders itself until the picture reports an error", () => {
    loaded?.mockReturnValue(0);
    render(<Avatar name="Ada Okafor" src="/avatars/ada.webp" />);
    expect(screen.getByRole("img", { name: "Ada Okafor" }).querySelector('img[src="/avatars/ada.webp"]')).not.toBeNull();
  });

  it("takes the first letters of the first and last word", () => {
    expect(initials("Ada Okafor")).toBe("AO");
    expect(initials("  ada  van der okafor ")).toBe("AO");
    expect(initials("Northwind")).toBe("N");
    expect(initials("")).toBe("?");
    expect(initials("Ada Okafor", 1)).toBe("A");
  });

  it("shows one letter at 20px, where two don't fit the circle", () => {
    render(<Avatar name="Ada Okafor" size={20} />);
    expect(screen.getByRole("img", { name: "Ada Okafor" })).toHaveTextContent(/^A$/);
  });

  it("names a group by its people and counts the rest", () => {
    render(<Avatar.Group people={[{ name: "Ada Okafor" }, { name: "Lena Park" }, { name: "Tomás Reyes" }, { name: "Mei Chen" }]} max={2} />);
    const g = screen.getByRole("group", { name: "Ada Okafor, Lena Park, Tomás Reyes, Mei Chen" });
    expect(g).toHaveTextContent("+2");
  });

  it("tries a new picture after the last one failed", () => {
    const { container, rerender } = render(<Avatar name="Ada Okafor" src="https://example.com/ada-old.png" />);
    fireEvent.error(container.querySelector("img")!);
    expect(screen.getByRole("img", { name: "Ada Okafor" })).toHaveTextContent("AO");
    rerender(<Avatar name="Ada Okafor" src="https://example.com/ada.png" />);
    expect(container.querySelector("img")).toHaveAttribute("src", "https://example.com/ada.png");
    expect(screen.getByRole("img", { name: "Ada Okafor" })).not.toHaveTextContent("AO");
  });

  it("shows its content after the avatars", () => {
    render(
      <Avatar.Group people={[{ name: "Ada Okafor" }]}>
        <button type="button">Invite people</button>
      </Avatar.Group>,
    );
    expect(screen.getByRole("group", { name: "Ada Okafor" })).toContainElement(screen.getByRole("button", { name: "Invite people" }));
  });

  it("separates overlapping avatars with a gap cut out of the one below, which works on any surface", () => {
    const { container } = render(<Avatar.Group size={32} people={[{ name: "Ada Okafor" }, { name: "Lin Park" }, { name: "Mira Sato" }]} max={2} />);
    const slots = [...container.querySelectorAll<HTMLElement>("[role=group] > span")];
    expect(slots).toHaveLength(3);
    expect(slots[0]).toHaveClass("cutout");
    expect(slots[0]!.style.getPropertyValue("--k-cut-x-ltr")).toBe("42px");
    expect(slots[0]!.style.getPropertyValue("--k-cut-r")).toBe("18px");
    expect(slots[1]).toHaveClass("cutout", "-ms-6");
    expect(slots[2]).not.toHaveClass("cutout");
    expect(slots[2]).toHaveTextContent("+1");
    expect(slots[2]!.firstElementChild).toHaveClass("mark-fill");
    expect(container.querySelector(".ring-panel")).toBeNull();
  });

  it("moves initials away from a cut, so the next face or the agent badge never takes a letter", () => {
    const { container } = render(<Avatar.Group size={32} people={[{ name: "Ada Okafor" }, { name: "Lin Park" }]} />);
    const [first, last] = [...container.querySelectorAll<HTMLElement>("[role=group] > span > span")];
    expect(first!.firstElementChild).toHaveClass("me-8");
    expect(last!.firstElementChild).toBeNull();
    render(<Avatar name="Tomas Reyes" size={28} agent={{ name: "Checkout assistant", model: "gpt-5" }} />);
    expect(screen.getByText("TR")).toHaveClass("me-4", "mb-4");
  });

  it("outlines a photo in its own shape, so a light picture keeps its edge without a grey line on it", () => {
    const { container } = render(<Avatar name="Ada Okafor" src="https://example.com/ada.png" />);
    expect(container.querySelector("img")).toHaveClass("image-outline");
    expect(container.querySelector(".shadow-ring")).toBeNull();
  });

  it("is a flat tile of its colour marked with the first letter, and a picture replaces the colour", () => {
    const { rerender } = render(<Avatar name="Search ranking" kind="org" color="var(--k-viz-1)" size={28} />);
    const tile = screen.getByRole("img", { name: "Search ranking" });
    expect(tile.textContent).toBe("S");
    expect(tile).toHaveClass("text-on-ink", "text-body");
    expect(tile.style.color).toBe("");
    expect(tile.style.backgroundColor).toBe("var(--k-viz-1)");
    rerender(<Avatar name="Search ranking" kind="org" color="var(--k-viz-1)" src="https://example.com/picture.png" />);
    const pictured = screen.getByRole("img", { name: "Search ranking" });
    expect(pictured.style.backgroundColor).toBe("");
    expect(pictured.querySelector("img")).toHaveAttribute("src", "https://example.com/picture.png");
  });

  it("letters a swatch's tile in the colour that keeps 4.5:1 on that swatch", () => {
    render(<Avatar name="Support triage" kind="org" color={SWATCHES[1]} size={28} />);
    const tile = screen.getByRole("img", { name: "Support triage" });
    expect(tile.style.backgroundColor).toBe("var(--k-swatch-2)");
    expect(tile.style.color).toBe("var(--k-swatch-2-ink)");
    expect(SWATCHES.map(swatchInk)).toEqual(swatches.map((_, i) => `var(--k-swatch-${i + 1}-ink)`));
    expect(inks).toHaveLength(SWATCHES.length);
    expect(swatchInk("var(--k-viz-1)")).toBeUndefined();
  });
});
