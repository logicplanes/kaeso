import { afterEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { PageHeader } from "./page-header.js";
import { Tabs } from "../tabs/tabs.js";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { Button } from "../button/button.js";
import { icons } from "../../icons/vocabulary.js";
import { phone } from "../../../test/phone.js";

afterEach(() => void vi.restoreAllMocks());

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

  it("starts its tabs beside the title", () => {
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
    const slot = screen.getByRole("tablist").closest(".tabs-room");
    expect(slot).toHaveClass("ml-8", "flex-1");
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
    // they're down to 14% of the header, from 56px in a small one to 160px in a wide one, so a page's name is never cut short for a tab.
    const heading = screen.getByRole("heading", { level: 1 });
    expect(heading.className).not.toMatch(/shrink-/);
    expect(screen.getByRole("tablist").closest(".tabs-room")).toHaveClass("flex-1");
    // The box around a back button and the title steps aside, so the back button never shrinks under the tabs.
    expect(heading.parentElement).toHaveClass("beside:contents");
  });
});

describe("PageHeader in a small window", () => {
  const bar = () => screen.getByRole("banner");

  it("is one line: the title over its place, both cut short where they don't fit, and the actions beside them", () => {
    phone();
    render(
      <PageHeader
        start={<button type="button">Back to aliases</button>}
        title="checkout-assistant-primary-reply-with-fallbacks-for-peak-traffic"
        place="Checkout assistant"
        actions={<button type="button">Save</button>}
      />,
    );
    const heading = screen.getByRole("heading", { level: 1 });
    const place = screen.getByText("Checkout assistant");
    expect(place.parentElement).toBe(heading.parentElement);
    expect(heading).not.toContainElement(place);
    expect(place).toHaveClass("truncate");
    expect(screen.getByText(/^checkout-assistant/)).toHaveClass("truncate");
    expect(heading.parentElement).toHaveClass("min-w-0");
    expect(bar().firstElementChild).toBe(screen.getByRole("button", { name: "Back to aliases" }));
    expect(bar()).toContainElement(screen.getByRole("button", { name: "Save" }));
    const css = readFileSync(join(process.cwd(), "src/styles/kaeso.css"), "utf8");
    expect(css).toMatch(/@utility page-head \{\s+@apply h-52 min-h-48 [^}]*@variant bar \{\s+height: auto;/);
  });

  it("leaves the place to the sidebar beside a wide window's page", () => {
    render(<PageHeader title="Prompts" place="Checkout assistant" />);
    expect(screen.queryByText("Checkout assistant")).toBeNull();
  });

  it("keeps the same line with tabs, actions or neither", () => {
    phone();
    const { rerender } = render(<PageHeader title="Prompts" />);
    const line = () => screen.getByRole("heading", { level: 1 }).parentElement!.className;
    const bare = line();
    rerender(<PageHeader title="Prompts" actions={<button type="button">New prompt</button>} />);
    expect(line()).toBe(bare);
  });
});
