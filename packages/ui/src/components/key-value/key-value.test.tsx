import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { KeyValue } from "./key-value.js";

const items = [
  { label: "Format", value: "OpenAI Responses → Anthropic Messages" },
  { label: "Upstream request", value: "req_011Cg1rpXo2L5DAnHsAAaHg2", mono: true, copy: "req_011Cg1rpXo2L5DAnHsAAaHg2" },
  { label: "Message", value: "The connection to the provider failed before the response was complete.", wrap: true, span: "row" as const },
];

describe("KeyValue", () => {
  it("lays label and value side by side by default", () => {
    const { container } = render(<KeyValue items={items} />);
    expect(container.querySelector("dl")).toHaveClass("grid-cols-kv");
    expect(screen.getByText("Format").tagName).toBe("DT");
  });

  it("divides pairs by one unbroken hairline per row and sets labels in the medium label style", () => {
    const { container } = render(<KeyValue items={items} />);
    const label = screen.getByText("Format");
    expect(label).toHaveClass("font-medium", "text-fg-secondary", "hairline-b", "pe-24");
    expect(label.nextElementSibling).toHaveClass("hairline-b");
    expect(container.querySelector("dl")?.className).not.toMatch(/gap-x/);
    render(<KeyValue layout="stacked" items={items.slice(0, 1)} />);
    expect(screen.getAllByText("Format")[1]?.parentElement).toHaveClass("hairline-b");
  });

  it("hangs a label and its value from their first line on one baseline, so a value stays level with a label that wraps", () => {
    render(<KeyValue items={[{ label: "Maximale Ausgabe-Tokens pro Anfrage im Projekt", value: "64.000" }, ...items.slice(1, 2)]} />);
    const label = screen.getByText(/Maximale Ausgabe-Tokens/);
    expect(label).toHaveClass("items-start", "pt-8", "pb-8", "leading-body");
    expect(label.nextElementSibling).toHaveClass("items-start", "pt-8", "pb-8");
    expect(label.nextElementSibling).not.toHaveClass("leading-body");
    expect(screen.getByText("Upstream request").nextElementSibling).toHaveClass("items-start", "pt-8", "leading-body");
  });

  it("puts pairs in columns that follow its own width in the grid layout", () => {
    const { container } = render(<KeyValue layout="grid" columns={4} items={items} />);
    expect(container.firstElementChild).toHaveClass("@container");
    const dl = container.querySelector("dl");
    expect(dl).toHaveClass("grid", "grid-cols-2", "@kv:grid-cols-4");
    expect(screen.getByText("Message").closest("dt")?.parentElement).toHaveClass("col-span-full");
    expect(screen.getByText("Format").closest("dt")?.nextElementSibling).toHaveClass("min-h-24");
  });

  it("keeps a long text value on one line and copies what it says", () => {
    render(<KeyValue layout="grid" items={items} />);
    expect(screen.getByText("OpenAI Responses → Anthropic Messages")).toHaveClass("truncate");
    expect(screen.getByRole("button", { name: "Copy" })).toBeInTheDocument();
    expect(screen.getByText(/The connection to the provider/)).toHaveClass("break-words");
  });

  it("puts a pair's action at the end of its row, past a value that wraps", () => {
    render(<KeyValue items={[{ label: "helpful", value: "Yes", wrap: true, action: <button type="button">Remove</button> }]} />);
    const action = screen.getByRole("button", { name: "Remove" }).parentElement;
    expect(action).toHaveClass("ms-auto", "shrink-0");
    expect(action?.parentElement?.tagName).toBe("DD");
    expect(action?.previousElementSibling).toHaveTextContent("Yes");
  });

  it("keeps the line breaks of a value that wraps, so a rewritten prompt reads line by line", () => {
    render(<KeyValue items={[{ label: "Rewritten text", value: "Mail [EMAIL_1]\nThe key is [API_KEY_1]", wrap: true }]} />);
    expect(screen.getByText(/Mail \[EMAIL_1\]/)).toHaveClass("whitespace-pre-line");
    expect(screen.getByText(/Mail \[EMAIL_1\]/).textContent).toBe("Mail [EMAIL_1]\nThe key is [API_KEY_1]");
  });

  it("keeps its rows at their own height beside a taller neighbour instead of stretching to fill", () => {
    const { container } = render(<KeyValue items={items} />);
    expect(container.querySelector("dl")).toHaveClass("content-start", "h-fit");
  });

  it("spans the column it sits in, so its hairlines reach the same edge as the sections around it", () => {
    const { container } = render(<KeyValue items={items} />);
    expect(container.querySelector("dl")).not.toHaveClass("self-start");
  });

  it("lets a cut value of any kind, and a cut grid label, be read in full from the keyboard", () => {
    // Without an observer, cut-off text measures itself as it mounts (text/truncated.test.tsx covers the observer).
    vi.stubGlobal("ResizeObserver", undefined);
    const spy = vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(999);
    render(<KeyValue layout="grid" items={[{ label: "Upstream request identifier", value: <span>req_011Cg1rpXo2L5DAnHsAAaHg2</span> }]} />);
    expect(screen.getByText("Upstream request identifier")).toHaveAttribute("tabindex", "0");
    expect(screen.getByText("req_011Cg1rpXo2L5DAnHsAAaHg2").parentElement).toHaveAttribute("tabindex", "0");
    spy.mockRestore();
    vi.unstubAllGlobals();
  });
});
