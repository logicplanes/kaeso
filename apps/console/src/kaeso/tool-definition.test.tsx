import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { obj, projectTool } from "~/test/fixtures/mcp";
import { applyLanguage } from "~/test/language";
import { ToolDefinition } from "./tool-definition";
import { Calls } from "./tool-facts";

describe("a tool's definition", () => {
  it("says that a schema is too large to be listed whole, and does without a description", () => {
    const wide = Object.fromEntries(Array.from({ length: 80 }, (_, i) => [`f${i}`, { type: "string" }]));
    const properties = Object.fromEntries(Array.from({ length: 60 }, (_, i) => [`o${i}`, { type: "object", properties: wide }]));
    render(<ToolDefinition tool={projectTool({ description: null as unknown as string, input_schema: obj({ type: "object", properties }) })} />);
    expect(screen.getByText(/This schema is too large to list all of it/)).toBeInTheDocument();
    expect(screen.queryByText("Whole description")).not.toBeInTheDocument();
  });
});

it("reads the calls as one sentence, also where a language puts words before the figure", async () => {
  await applyLanguage("zh-CN");
  const { container } = render(<Calls count={3} />);
  expect(container).toHaveTextContent(/^\D*7\D+3\D+$/);
});
