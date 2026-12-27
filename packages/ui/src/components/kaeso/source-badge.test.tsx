import { describe, expect, it } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { SOURCE_NAMES, SourceBadge } from "./source-badge.js";
import { brandMarks } from "./brands.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";

describe("SourceBadge", () => {
  it.each(Object.keys(SOURCE_NAMES))("is an image named after the product of %s, with its owner's mark or an icon", async (kind) => {
    render(<SourceBadge kind={kind} />);
    await act(() => lazyModulesSettled());
    const tile = screen.getByRole("img", { name: SOURCE_NAMES[kind]! });
    const mark = brandMarks().source[kind];
    expect(tile).toHaveClass("size-20");
    expect(tile.querySelectorAll("svg")).toHaveLength(mark ? 0 : 1);
    if (mark) expect(tile.querySelector("img")).toHaveAttribute("src", mark.image);
  });

  it("shows its name beside the tile, which then hides from assistive technology", () => {
    render(<SourceBadge kind="openrouter" name="OpenRouter, build server" withName size="sm" />);
    expect(screen.getByText("OpenRouter, build server")).toBeInTheDocument();
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
    expect(document.querySelector("[data-source=openrouter]")).toHaveClass("size-16");
  });

  it("hides a decorative tile from assistive technology", () => {
    render(<SourceBadge kind="gemini_cli" decorative />);
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
    expect(document.querySelector("[data-source=gemini_cli]")).toHaveAttribute("aria-hidden", "true");
  });

  it("shows an icon for kinds without a mark, the gateway icon for the gateways, and the source icon for unknown ones", () => {
    const { container } = render(
      <>
        <SourceBadge kind="litellm" />
        <SourceBadge kind="openrouter" />
        <SourceBadge kind="http" />
        <SourceBadge kind="carrier_pigeon" name="  " />
      </>,
    );
    const drawing = (name: string) => screen.getByRole("img", { name }).querySelector("svg")!.innerHTML;
    expect(drawing("OpenRouter")).toBe(drawing("LiteLLM"));
    expect(drawing("HTTP")).not.toBe(drawing("LiteLLM"));
    expect(drawing("carrier_pigeon")).not.toBe(drawing("LiteLLM"));
    expect(container.querySelectorAll("svg")).toHaveLength(4);
  });
});

describe("SourceBadge sizes", () => {
  it("match a provider tile's", async () => {
    const { KAESO_PROVIDER_BADGE_VARIANTS } = await import("./identity.js");
    const { KAESO_SOURCE_BADGE_VARIANTS } = await import("./source-badge.js");
    for (const size of ["sm", "md", "lg", "xl"] as const)
      expect(KAESO_SOURCE_BADGE_VARIANTS.size[size].classes).toBe(KAESO_PROVIDER_BADGE_VARIANTS.size[size].classes);
  });
});
