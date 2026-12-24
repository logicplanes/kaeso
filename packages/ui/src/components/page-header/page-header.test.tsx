import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { PageHeader } from "./page-header.js";
import { Tabs } from "../tabs/tabs.js";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { Button } from "../button/button.js";
import { icons } from "../../icons/vocabulary.js";

describe("PageHeader", () => {
  it("on a phone, makes only a page's own action round: a switch that is on keeps its word", () => {
    const css = readFileSync(join(process.cwd(), "src/styles/kaeso.css"), "utf8");
    const rule = /@utility phone-primary-round \{\s+& ([^{]+) \{/.exec(css)?.[1] ?? "";
    render(
      <PageHeader
        title="Request logs"
        actions={
          <>
            <Button variant="primary" leadingIcon={icons.refresh} aria-pressed>
              Live
            </Button>
            <Button variant="primary" leadingIcon={icons.add}>
              Create key
            </Button>
          </>
        }
      />,
    );
    expect(screen.getByRole("button", { name: "Live" }).matches(rule)).toBe(false);
    expect(screen.getByRole("button", { name: "Create key" }).matches(rule)).toBe(true);
  });

  it("starts its tabs on the gutter, so a selected pill lines up with the toolbar under it on a phone", () => {
    render(
      <PageHeader
        title="Models"
        tabs={
          <Tabs variant="pill" defaultValue="catalogue">
            <Tabs.List aria-label="Models">
              <Tabs.Tab value="catalogue">Catalogue</Tabs.Tab>
              <Tabs.Tab value="aliases">Aliases</Tabs.Tab>
            </Tabs.List>
          </Tabs>
        }
      />,
    );
    const slot = screen.getByRole("tablist").parentElement!.parentElement!;
    expect(slot).toHaveClass("basis-full", "sm:ml-8");
    expect(slot.className).not.toMatch(/(^| )-ml-/);
    expect(screen.getByRole("banner")).toHaveClass("px-gutter");
  });

  it("keeps a page's whole title beside its tabs, which take the room that's left and scroll", () => {
    render(
      <PageHeader
        title="checkout-assistant-primary-reply-with-fallbacks-for-peak-traffic"
        tabs={
          <Tabs variant="pill" defaultValue="editor">
            <Tabs.List aria-label="Alias views">
              <Tabs.Tab value="editor">Editor</Tabs.Tab>
              <Tabs.Tab value="test">Test</Tabs.Tab>
              <Tabs.Tab value="audit">Audit log</Tabs.Tab>
            </Tabs.List>
          </Tabs>
        }
      />,
    );
    // The tabs start at no width beside the title, so only the room the title leaves is theirs; a title gives way only once
    // they're down to 160px, so a page's name is never cut short for a tab.
    const heading = screen.getByRole("heading", { level: 1 });
    expect(heading).toHaveClass("sm:flex-initial");
    expect(heading.className).not.toMatch(/shrink-/);
    expect(screen.getByRole("tablist").parentElement!.parentElement).toHaveClass("sm:flex-1", "tabs-room");
    // The box around a back button and the title steps aside, so the back button never shrinks under the tabs.
    expect(heading.parentElement).toHaveClass("sm:contents");
  });
});

describe("PageHeader on a phone", () => {
  it("moves the actions under a title that doesn't fit beside them, instead of cutting the title short", () => {
    render(<PageHeader title="Anfrageprotokolle für alle Projekte der Organisation" actions={<button type="button">Exportieren</button>} />);
    const heading = screen.getByRole("heading", { level: 1 });
    // flex-auto starts the title at its whole width, so a wrapping header breaks before the actions rather than shrinking it.
    expect(heading.parentElement).toHaveClass("min-w-0", "flex-auto", "shrink-4", "sm:contents", "max-sm:min-w-96");
    expect(heading.parentElement).not.toHaveClass("flex-1");
    expect(screen.getByRole("banner")).toHaveClass("page-head");
    expect(readFileSync(join(process.cwd(), "src/styles/kaeso.css"), "utf8")).toMatch(/@utility page-head \{\s+@apply [^;]*flex-wrap [^;]*sm:flex-nowrap/);
    expect(screen.getByText(/^Anfrageprotokolle/)).toHaveClass("truncate");
    expect(screen.getByRole("button", { name: "Exportieren" }).parentElement).toHaveClass("ml-auto", "shrink-0");
  });

  it("keeps the title at the same height on a page with tabs and no actions as on one with actions", () => {
    const tabs = (
      <Tabs variant="pill" defaultValue="active">
        <Tabs.List aria-label="Prompts">
          <Tabs.Tab value="active">Active</Tabs.Tab>
          <Tabs.Tab value="archived">Archived</Tabs.Tab>
        </Tabs.List>
      </Tabs>
    );
    const { unmount } = render(<PageHeader title="Prompts" tabs={tabs} />);
    const bare = screen.getByRole("heading", { level: 1 }).parentElement?.className;
    unmount();
    render(<PageHeader title="Prompts" tabs={tabs} actions={<button type="button">New prompt</button>} />);
    // The title's row is as tall as the actions' 32px buttons whether or not they are there.
    expect(bare).toContain("max-sm:min-h-32");
    expect(screen.getByRole("heading", { level: 1 }).parentElement).toHaveClass("max-sm:min-h-32");
  });

  it("keeps a back button on the title's line when a long title sends the actions under it", () => {
    render(
      <PageHeader
        start={<button type="button">Back to aliases</button>}
        title="checkout-assistant-primary-reply-with-fallbacks-for-peak-traffic"
        actions={<button type="button">Save</button>}
      />,
    );
    const back = screen.getByRole("button", { name: "Back to aliases" });
    expect(back.parentElement).toBe(screen.getByRole("heading", { level: 1 }).parentElement);
    expect(back.parentElement).not.toHaveClass("flex-wrap");
    expect(screen.getByRole("button", { name: "Save" }).parentElement?.parentElement).toBe(screen.getByRole("banner"));
  });

  it("wraps actions wider than the page onto another line instead of running them off the edge", () => {
    render(
      <PageHeader
        title="Analysen"
        actions={
          <>
            <button type="button">USD</button>
            <button type="button">Letzte 30 Tage</button>
            <button type="button">Teilen</button>
          </>
        }
      />,
    );
    expect(screen.getByRole("button", { name: "Teilen" }).parentElement).toHaveClass("max-w-full", "flex-wrap", "justify-end");
  });
});
