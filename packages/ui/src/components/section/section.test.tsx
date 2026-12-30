import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { Button } from "../button/button.js";
import { Segmented } from "../segmented/segmented.js";
import { Section } from "./section.js";

describe("Section", () => {
  it("keeps its actions inside the header's width, wrapping them on a narrow screen", () => {
    render(
      <Section title="Breakdown" description="Requests, errors, tokens and cost in the period" actions={<Button size="sm">Download CSV</Button>}>
        <p>Rows</p>
      </Section>,
    );
    const actions = screen.getByRole("button", { name: "Download CSV" }).parentElement;
    expect(actions).toHaveClass("max-w-full", "flex-wrap");
  });

  it("lets a control among its actions narrow to the header, so a long one scrolls inside itself instead of the page", () => {
    const options = ["day", "model", "key", "member", "route", "client"].map((v) => ({ value: v, label: `By ${v}` }));
    render(
      <Section
        title="Breakdown"
        actions={
          <span className="flex flex-wrap items-center gap-8">
            <Segmented aria-label="Group by" size="sm" options={options} />
            <Button size="sm">Download CSV</Button>
          </span>
        }
      >
        <p>Rows</p>
      </Section>,
    );
    const group = screen.getByRole("radiogroup", { name: "Group by" });
    expect(group).toHaveClass("max-w-full");
    expect(group.parentElement?.parentElement).toHaveClass("*:min-w-0", "*:max-w-full");
  });

  it("keeps the title's line as high beside a button as without one, so every heading stands as far from its content", () => {
    const { rerender } = render(
      <Section title="Models" description="Every model its owner may use" actions={<Button size="sm">Edit</Button>}>
        <p>Rows</p>
      </Section>,
    );
    const heading = () => screen.getByRole("heading", { name: "Models" });
    expect(heading().parentElement).toHaveClass("min-h-24");
    expect(heading().closest("header"), "the actions stand in the middle of the title and its description").toHaveClass("items-center");
    expect(screen.getByRole("button", { name: "Edit" }).parentElement, "the button's 32px count as the line's 24").toHaveClass("-my-4", "min-h-32");
    rerender(
      <Section title="Models">
        <p>Rows</p>
      </Section>,
    );
    expect(heading().parentElement).toHaveClass("min-h-24");
  });

  it("breaks a name without spaces instead of pushing its actions out of a sheet", () => {
    render(
      <Section title="a-long-name-for-a-prompt-that-somebody-really-uses-in-production" actions={<button type="button">Edit</button>}>
        <p>Rows</p>
      </Section>,
    );
    expect(screen.getByRole("heading", { level: 2 })).toHaveClass("min-w-0", "wrap-break-word");
  });

  it("keeps a section's actions beside a long title instead of dropping them under it at the start", () => {
    render(
      <Section title="Internationale Forschungs- und Entwicklungsgesellschaft für Sprachmodelle" actions={<button type="button">Leave organization</button>}>
        <p>Rows</p>
      </Section>,
    );
    const titleBlock = screen.getByRole("heading", { name: /^Internationale/ }).parentElement!.parentElement!;
    expect(titleBlock, "the title grows beside the actions and keeps 240px, on a phone 120, before they wrap under it").toHaveClass(
      "min-w-0",
      "grow",
      "basis-120",
      "sm:basis-240",
    );
    expect(titleBlock).not.toHaveClass("sm:flex-1");
  });

  it("lets a section's description run to the actions, so an 80-character description stays on one line", () => {
    render(
      <Section spacing="settings" title="Storage" description="Die gesamte Installation; jede Organisation sieht ihren eigenen unter Protokollierung.">
        <p>Rows</p>
      </Section>,
    );
    expect(screen.getByText(/^Die gesamte Installation/)).not.toHaveClass("max-w-prose");
  });
});

describe("Section's rule", () => {
  it("parts sections by room alone, and heads a document's by a larger title on a line when asked", () => {
    const { rerender } = render(
      <Section title="Limits">
        <p>rows</p>
      </Section>,
    );
    const heading = () => screen.getByRole("heading", { name: "Limits" });
    expect(heading()).toHaveClass("text-body-lg", "font-semibold");
    expect(heading().closest("header")!.className).not.toMatch(/rule/);
    rerender(
      <Section title="Limits" rule>
        <p>rows</p>
      </Section>,
    );
    expect(heading()).toHaveClass("text-title-sm");
    expect(heading().closest("header")).toHaveClass("rule-b");
  });
});

describe("Section on a settings page", () => {
  it("heads its rows from above, with the actions beside the heading and its description, in the middle of both", () => {
    render(
      <Section spacing="settings" title="Guardrails" description="Checks on this project's requests." actions={<button type="button">Choose</button>}>
        <p>rows</p>
      </Section>,
    );
    const heading = screen.getByRole("heading", { level: 2, name: "Guardrails" });
    const action = screen.getByRole("button", { name: "Choose" });
    const header = heading.closest("header")!;
    const [text, end] = [...header.children];
    expect(header).toHaveClass("items-center");
    expect(text).toContainElement(heading);
    expect(text).toContainElement(screen.getByText("Checks on this project's requests."));
    expect(end).toContainElement(action);
    expect(header.nextElementSibling).toBe(screen.getByText("rows"));
    expect(header.className).not.toMatch(/rule/);
  });

  it("draws no heading without a title and actions", () => {
    render(
      <Section spacing="settings">
        <p>alone</p>
      </Section>,
    );
    expect(screen.queryByRole("heading")).not.toBeInTheDocument();
    expect(screen.getByText("alone").parentElement?.children).toHaveLength(1);
  });
});
