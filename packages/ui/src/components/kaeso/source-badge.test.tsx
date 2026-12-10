import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { SOURCE_MARK_LOOKS, SOURCE_MARKS, SOURCE_NAMES, SourceBadge } from "./source-badge.js";

describe("SourceBadge", () => {
  it("is an image named after the kind's product, drawn with its mark", () => {
    render(<SourceBadge kind="opentelemetry" />);
    const tile = screen.getByRole("img", { name: "OpenTelemetry" });
    expect([...tile.querySelectorAll("path")].map((path) => path.getAttribute("d"))).toEqual(SOURCE_MARK_LOOKS.opentelemetry!.parts!.map((part) => part.d));
    expect(tile).toHaveClass("size-20");
  });

  it("shows the source icon and the product's name for a client whose mark Kaeso holds back", () => {
    render(
      <>
        <SourceBadge kind="claude_code" />
        <SourceBadge kind="codex" />
        <SourceBadge kind="gemini_cli" />
        <SourceBadge kind="antigravity" />
        <SourceBadge kind="grok" />
      </>,
    );
    for (const name of ["Claude Code", "Codex", "Gemini CLI", "Antigravity", "Grok Build TUI"]) {
      const tile = screen.getByRole("img", { name });
      expect(tile.querySelectorAll("svg")).toHaveLength(1);
      expect(Object.values(SOURCE_MARKS)).not.toContain(tile.querySelector("path")?.getAttribute("d"));
    }
  });

  it("draws each client's mark in its maker's colours", () => {
    const colours = (kind: string) => {
      const { container, unmount } = render(<SourceBadge kind={kind} />);
      const svg = container.querySelector("svg")!;
      const found = [svg, ...svg.querySelectorAll("path, stop")].flatMap((el) => [...el.classList].filter((c) => c.startsWith("text-")));
      unmount();
      return [...new Set(found)];
    };
    expect(colours("opentelemetry")).toEqual(["text-mark-opentelemetry-orange", "text-mark-opentelemetry-blue"]);
  });

  it("colours the published marks without changing them, and splits OpenTelemetry's into its two colours shape for shape", () => {
    for (const [kind, look] of Object.entries(SOURCE_MARK_LOOKS)) {
      if (kind === "opentelemetry") continue;
      expect(look.d ?? look.parts?.[0]?.d, kind).toBe(SOURCE_MARKS[kind]);
    }
    const shapes = (d: string) => (d.match(/z/gi) ?? []).length;
    const otel = SOURCE_MARK_LOOKS.opentelemetry!.parts!;
    expect(otel).toHaveLength(2);
    expect(shapes(otel[0]!.d) + shapes(otel[1]!.d)).toBe(shapes(SOURCE_MARKS.opentelemetry!));
    expect(Object.keys(SOURCE_MARK_LOOKS).sort()).toEqual(Object.keys(SOURCE_MARKS).sort());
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

  it("draws only OpenTelemetry's mark, and names every other kind with an icon", () => {
    expect(Object.keys(SOURCE_MARKS)).toEqual(["opentelemetry"]);
    expect(Object.keys(SOURCE_NAMES).filter((k) => !SOURCE_MARKS[k])).toEqual([
      "claude_code",
      "codex",
      "gemini_cli",
      "antigravity",
      "http",
      "litellm",
      "openrouter",
      "grok",
    ]);
  });
});

describe("SourceBadge sizes", () => {
  it("match a provider tile's", async () => {
    const { KAESO_IDENTITY_VARIANTS } = await import("./identity.js");
    const { KAESO_SOURCE_BADGE_VARIANTS } = await import("./source-badge.js");
    for (const size of ["sm", "md", "lg", "xl"] as const)
      expect(KAESO_SOURCE_BADGE_VARIANTS.size[size].classes).toBe(KAESO_IDENTITY_VARIANTS.provider[size].classes);
  });
});
