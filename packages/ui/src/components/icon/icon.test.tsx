import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { Icon } from "./icon.js";
import { icons } from "../../icons/vocabulary.js";
import { ICON_GROUPS } from "../../icons/groups.js";

describe("Icon", () => {
  it("is hidden by default and keeps its name when labelled, whatever else it is given", () => {
    const { container } = render(
      <>
        <Icon icon={icons.key} />
        <Icon icon={icons.key} label="Key" aria-hidden />
      </>,
    );
    expect(container.querySelectorAll("svg")[0]).toHaveAttribute("aria-hidden", "true");
    expect(screen.getByRole("img", { name: "Key" })).not.toHaveAttribute("aria-hidden");
  });

  it("draws in the text's color, with a line as heavy at 24px as at 14px", () => {
    const { container } = render(
      <>
        <Icon icon={icons.key} size="xs" />
        <Icon icon={icons.key} size="xl" />
      </>,
    );
    const drawn = [...container.querySelectorAll("svg")].map((svg) => [svg.getAttribute("viewBox"), svg.getAttribute("stroke")]);
    expect(drawn).toEqual([
      ["0 0 16 16", "currentColor"],
      ["0 0 16 16", "currentColor"],
    ]);
    const lines = [...container.querySelectorAll("svg")].map((svg) => (Number(svg.getAttribute("stroke-width")) * Number(svg.getAttribute("width"))) / 16);
    for (const line of lines) {
      expect(line).toBeGreaterThan(1.1);
      expect(line).toBeLessThanOrEqual(1.5);
    }
  });

  it("files every name of the vocabulary under exactly one group of the reference", () => {
    const filed: string[] = Object.values(ICON_GROUPS).flat();
    expect([...filed].sort()).toEqual(Object.keys(icons).sort());
  });

  it("draws every Kaeso object differently, so two of them never look alike", () => {
    const objects = ICON_GROUPS["Kaeso objects"];
    expect(new Set(objects.map((name) => icons[name])).size).toBe(objects.length);
  });

  it("draws a company's mark only for that company, never as a generic icon", async () => {
    const drawings: Record<string, unknown> = await import("../../icons/drawings.js");
    const primerMarks = [
      "Copilot",
      "CopilotError",
      "CopilotWarning",
      "Dependabot",
      "Hubot",
      "LogoGist",
      "LogoGithub",
      "LockupGithub",
      "MarkGithub",
      "Mcp",
      "Squirrel",
      "Vscode",
    ];
    expect(primerMarks.filter((name) => name in drawings)).toEqual(["MarkGithub"]);
    expect(Object.entries(icons).flatMap(([name, drawing]) => (drawing === drawings.MarkGithub ? [name] : []))).toEqual(["github"]);
  });

  it("draws agents, service accounts and the right arrow with the drawings made for them", async () => {
    const drawings = await import("../../icons/drawings.js");
    expect(icons.agent).toBe(drawings.Agent);
    expect(icons.serviceAccount).toBe(drawings.Badge);
    expect(icons.arrowRight).toBe(drawings.ArrowRight);
    expect(icons.arrowRight).not.toBe(icons.chevronRight);
  });

  it("fills the body of a drawing and cuts its details out, with a mask of its own for each icon", () => {
    const { container } = render(
      <>
        <Icon icon={icons.guardrail} filled />
        <Icon icon={icons.guardrail} filled />
      </>,
    );
    const masks = [...container.querySelectorAll("mask")].map((mask) => mask.id);
    expect(new Set(masks).size).toBe(2);
    const bodies = [...container.querySelectorAll("svg > g")];
    expect(bodies.map((body) => body.getAttribute("mask"))).toEqual(masks.map((id) => `url(#${id})`));
    for (const body of bodies) expect(body).toHaveAttribute("fill", "currentColor");
  });

  it("draws a heavier line where a filled icon has no body to fill", () => {
    const { container } = render(
      <>
        <Icon icon={icons.code} />
        <Icon icon={icons.code} filled />
      </>,
    );
    const [line, filled] = [...container.querySelectorAll("svg")].map((svg) => Number(svg.getAttribute("stroke-width")));
    expect(filled).toBeGreaterThan(line!);
  });

  it("gives every icon a filled form that differs from its line form", () => {
    for (const [name, icon] of Object.entries(icons)) {
      if (name === "github") continue;
      const { container } = render(
        <>
          <Icon icon={icon} />
          <Icon icon={icon} filled />
        </>,
      );
      const [line, filled] = [...container.querySelectorAll("svg")].map((svg) => svg.outerHTML);
      expect(filled, name).not.toBe(line);
    }
  });

  it("draws one icon until it changes, then shrinks the old one out as the new one grows in", () => {
    const { container, rerender } = render(<Icon icon={icons.copy} label="Copy" />);
    expect(container.querySelectorAll("svg")).toHaveLength(1);
    rerender(<Icon icon={icons.check} label="Copied" />);
    const [out, inn] = container.querySelectorAll("svg");
    expect(out).toHaveClass("icon-swap-out");
    expect(inn).toHaveClass("icon-swap-in");
    expect(screen.getByRole("img", { name: "Copied" })).toContainElement(inn as unknown as HTMLElement);
    rerender(<Icon icon={icons.copy} />);
    expect(container.querySelectorAll("svg")).toHaveLength(2);
    expect(container.firstElementChild).toHaveAttribute("aria-hidden", "true");
  });
});
