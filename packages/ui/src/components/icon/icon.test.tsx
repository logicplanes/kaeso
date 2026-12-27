import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { Icon } from "./icon.js";
import { icons } from "../../icons/vocabulary.js";
import { iconMeanings } from "../../icons/meanings.js";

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

  it("says once what each name stands for, the deprecated second names excepted", () => {
    const said = Object.values(iconMeanings).flatMap((group) => Object.keys(group));
    expect([...said, "reveal", "switcher"].sort()).toEqual(Object.keys(icons).sort());
    expect([icons.reveal, icons.switcher]).toEqual([icons.show, icons.unfold]);
  });

  it("draws every idea of Kaeso's differently: only a saved prompt and a PDF are the same page of text", () => {
    const names = Object.keys(iconMeanings.Kaeso) as (keyof typeof iconMeanings.Kaeso)[];
    const alike = names.filter((name, i) => names.findIndex((other) => icons[other] === icons[name]) !== i);
    expect(alike).toEqual(["pdf"]);
    expect(icons.pdf).toBe(icons.prompt);
  });

  it("shows no place of the console with the mark of a state", () => {
    const states = Object.keys(iconMeanings.States).map((name) => icons[name as keyof typeof icons]);
    for (const name of Object.keys(iconMeanings.Kaeso)) expect(states, name).not.toContain(icons[name as keyof typeof icons]);
  });

  it("takes the color of the text around it where the system sets the colors, whatever color it was given", () => {
    const { container, rerender } = render(<Icon icon={icons.copy} className="text-fg-tertiary" />);
    expect(container.firstElementChild).toHaveClass("text-fg-tertiary", "forced-colors:text-current");
    rerender(<Icon icon={icons.check} className="text-fg-tertiary" />);
    expect(container.firstElementChild).toHaveClass("forced-colors:text-current");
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
    expect(icons.serviceAccount).toBe(drawings.ServiceAccount);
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
