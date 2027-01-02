import { describe, expect, it } from "vitest";
import { render } from "@testing-library/react";
import { Icon } from "../components/icon/index.js";
import { icons } from "./vocabulary.js";
import { iconMeanings } from "./meanings.js";

describe("Kaeso's icons", () => {
  it("says once what each name stands for", () => {
    const said = Object.values(iconMeanings).flatMap((group) => Object.keys(group));
    expect(said.sort()).toEqual(Object.keys(icons).sort());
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

  it("draws a company's mark only for that company, never as a generic icon", async () => {
    const drawings: Record<string, unknown> = await import("./drawings.js");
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
    const drawings = await import("./drawings.js");
    expect(icons.agent).toBe(drawings.Agent);
    expect(icons.serviceAccount).toBe(drawings.ServiceAccount);
    expect(icons.arrowRight).toBe(drawings.ArrowRight);
    expect(icons.arrowRight).not.toBe(icons.chevronRight);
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
});
