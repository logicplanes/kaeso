import { afterEach, describe, expect, it, vi } from "vitest";
import { useState } from "react";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppFrame } from "../app-frame/app-frame.js";
import { PageHeader } from "./page-header.js";
import { Tabs } from "@logicplanes/taso/tabs";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { Button } from "@logicplanes/taso/button";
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
    expect(slot).toHaveClass("ml-8");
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
    // How the two share the room is the browser's to say: the site's layout test measures it.
    const heading = screen.getByRole("heading", { level: 1 });
    expect(heading.className).not.toMatch(/shrink-/);
    expect(screen.getByRole("tablist").closest(".tabs-room")).not.toBeNull();
    // Without a box around the title, what stands before it never shrinks under the tabs.
    expect(heading.parentElement).toBe(screen.getByRole("banner"));
  });
});

describe("PageHeader's way back", () => {
  it("stands before the title and leads where its name says", () => {
    render(<PageHeader start={<AppFrame.BackButton label="API keys" href="/keys" />} title="Tokens" />);
    const back = screen.getByRole("link", { name: "API keys" });
    expect(back).toHaveAttribute("href", "/keys");
    expect(back.compareDocumentPosition(screen.getByRole("heading", { name: "Tokens" }))).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
    // The button that brings a collapsed sidebar back stands before it.
    expect(back.previousElementSibling).toHaveAttribute("data-sidebar-expand");
  });

  it("takes the menu button's place on a phone", async () => {
    phone();
    const leave = vi.fn();
    render(<PageHeader start={<AppFrame.BackButton label="Back to aliases" onClick={leave} />} title="support" />);
    expect(screen.queryByRole("button", { name: "Open navigation" })).toBeNull();
    const back = screen.getByRole("button", { name: "Back to aliases" });
    expect(back).toHaveAttribute("data-leads-back");
    await userEvent.click(back);
    expect(leave).toHaveBeenCalledOnce();
  });
});

describe("AppFrame.BackButton", () => {
  it("leaves the keyboard's place to the menu button of the page it leads to", async () => {
    phone();
    function App() {
      const [inner, setInner] = useState(true);
      return (
        <AppFrame sidebar={null}>
          {inner ? (
            <PageHeader key="inner" start={<AppFrame.BackButton label="API keys" onClick={() => setInner(false)} />} title="Tokens" />
          ) : (
            <PageHeader key="outer" start={<AppFrame.MenuButton />} title="API keys" />
          )}
        </AppFrame>
      );
    }
    render(<App />);
    screen.getByRole("button", { name: "API keys" }).focus();
    await userEvent.keyboard("{Enter}");
    const bar = screen.getByRole("heading", { name: "API keys" }).closest<HTMLElement>("[data-page-bar]")!;
    expect(within(bar).getByRole("button", { name: "Open navigation" })).toHaveFocus();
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
    expect(css).toMatch(/@utility page-head \{\s+@apply h-52 min-h-48 [^@]*@variant bar \{\s+height: auto;/);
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
