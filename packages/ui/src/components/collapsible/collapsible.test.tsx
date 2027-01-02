import { render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { CodeBlock } from "@logicplanes/taso/code-block";
import { DiffView } from "../code-block/diff-view.js";
import { JsonView } from "../code-block/json-view.js";
import { RankList } from "../dashboard/rank-list.js";
import { Collapsible } from "@logicplanes/taso/collapsible";

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("Collapsible", () => {
  it("lets a list's rows reach out, so that their words stand under the title", () => {
    render(
      <Collapsible title="Most common errors" defaultOpen>
        <RankList aria-label="Errors" items={[{ id: "a", label: "Overloaded", value: "108" }]} />
        <RankList aria-label="None" items={[]} empty="No failures to group." />
      </Collapsible>,
    );
    expect(screen.getByRole("list", { name: "Errors" })).toHaveClass("-mx-12");
    expect(screen.getByText("No failures to group.")).not.toHaveClass("px-12");
  });

  it("holds code without a second surface, unless one is asked for", () => {
    const { container } = render(
      <Collapsible title="What's sent" defaultOpen>
        <CodeBlock code="a" lang="text" />
        <JsonView value={{ a: 1 }} />
        <DiffView before="a" after="b" />
      </Collapsible>,
    );
    expect(container.querySelectorAll(".collapse-body .rounded-group")).toHaveLength(0);
    const { container: asked } = render(
      <Collapsible title="Asked for" defaultOpen>
        <CodeBlock code="a" lang="text" surface="well" />
      </Collapsible>,
    );
    expect(asked.querySelectorAll(".collapse-body .rounded-group")).toHaveLength(1);
  });
});
