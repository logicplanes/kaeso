import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { KeyValue } from "./key-value.js";

const items = [
  { label: "Format", value: "OpenAI Responses → Anthropic Messages" },
  { label: "Upstream request", value: "req_011Cg1rpXo2L5DAnHsAAaHg2", mono: true, copy: "req_011Cg1rpXo2L5DAnHsAAaHg2" },
  { label: "Message", value: "The connection to the provider failed before the response was complete.", span: "row" as const },
];

describe("KeyValue", () => {
  it("lays label and value side by side by default", () => {
    const { container } = render(<KeyValue items={items} />);
    expect(container.querySelector("dl")).toHaveClass("grid-cols-kv");
    expect(screen.getByText("Format").tagName).toBe("DT");
  });

  it("sets labels in the medium label style and draws no lines between pairs", () => {
    const { container } = render(<KeyValue items={items} />);
    expect(screen.getByText("Format")).toHaveClass("font-medium", "text-fg-secondary");
    expect(container.innerHTML).not.toMatch(/hairline/);
  });

  it("starts with its first word and ends with its last, so a heading above keeps its distance", () => {
    const { container, rerender } = render(<KeyValue items={items} />);
    expect(container.querySelector("dl")).toHaveClass("-my-6");
    expect(screen.getByText("Format")).toHaveClass("py-6");
    expect(screen.getByText("Format").nextElementSibling).toHaveClass("py-6");
    for (const layout of ["stacked", "grid"] as const) {
      rerender(<KeyValue items={items} layout={layout} />);
      expect(container.querySelector("dl")).toHaveClass("-my-6");
      expect(screen.getByText("Format").closest("dl > div")).toHaveClass("py-6");
    }
    rerender(<KeyValue items={items} className="-my-8" />);
    expect(container.querySelector("dl"), "a caller that took it back by hand doesn't take it twice").not.toHaveClass("-my-6");
  });

  it("hangs a label and its value from their first line on one baseline, so a value stays level with a label that wraps", () => {
    render(<KeyValue items={[{ label: "Maximale Ausgabe-Tokens pro Anfrage im Projekt", value: "64.000" }, ...items.slice(1, 2)]} />);
    const label = screen.getByText(/Maximale Ausgabe-Tokens/);
    expect(label).toHaveClass("leading-body", "wrap-anywhere");
    expect(label.nextElementSibling).toHaveClass("items-start", "text-body");
    expect(screen.getByText("Upstream request").nextElementSibling).toHaveClass("items-start", "text-small", "leading-body");
  });

  it("puts pairs in columns that follow its own width in the grid layout", () => {
    const { container } = render(<KeyValue layout="grid" columns={4} items={items} />);
    expect(container.firstElementChild).toHaveClass("@container");
    const dl = container.querySelector("dl");
    expect(dl).toHaveClass("grid", "grid-cols-2", "@kv:grid-cols-4");
    expect(screen.getByText("Message").closest("dt")?.parentElement).toHaveClass("col-span-full");
  });

  it("shows a value whole, however long, and cuts it only where one line is asked for", () => {
    const { rerender } = render(<KeyValue items={items} />);
    for (const text of [/OpenAI Responses →/, /req_011C/, /The connection to the provider/]) {
      expect(screen.getByText(text)).toHaveClass("wrap-anywhere");
      expect(screen.getByText(text)).not.toHaveClass("truncate");
    }
    expect(screen.getByRole("button", { name: "Copy" })).toBeInTheDocument();
    rerender(<KeyValue items={[{ label: "User agent", value: "Mozilla/5.0", wrap: false }]} />);
    expect(screen.getByText("Mozilla/5.0")).toHaveClass("truncate");
  });

  it("puts a dash where there is no value, and keeps a zero", () => {
    render(
      <KeyValue
        items={[
          { label: "Client IP", value: "" },
          { label: "Key", value: null },
          { label: "Keepalives", value: 0 },
        ]}
      />,
    );
    expect(screen.getByText("Client IP").nextElementSibling).toHaveTextContent(/^—$/);
    expect(screen.getByText("Key").nextElementSibling).toHaveTextContent(/^—$/);
    expect(screen.getByText("Keepalives").nextElementSibling).toHaveTextContent(/^0$/);
  });

  it("puts a pair's action at the end of its row, past a value that wraps", () => {
    render(<KeyValue items={[{ label: "helpful", value: "Yes", action: <button type="button">Remove</button> }]} />);
    const action = screen.getByRole("button", { name: "Remove" }).parentElement;
    expect(action).toHaveClass("ms-auto", "shrink-0");
    expect(action?.parentElement?.tagName).toBe("DD");
    expect(action?.previousElementSibling).toHaveTextContent("Yes");
  });

  it("keeps the line breaks of a value that wraps, so a rewritten prompt reads line by line", () => {
    render(<KeyValue items={[{ label: "Rewritten text", value: "Mail [EMAIL_1]\nThe key is [API_KEY_1]" }]} />);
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

  it("lets a value cut to one line, and a cut grid label, be read in full from the keyboard", () => {
    // Without an observer, cut-off text measures itself as it mounts (text/truncated.test.tsx covers the observer).
    vi.stubGlobal("ResizeObserver", undefined);
    const spy = vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(999);
    render(<KeyValue layout="grid" items={[{ label: "Upstream request identifier", value: <span>req_011Cg1rpXo2L5DAnHsAAaHg2</span>, wrap: false }]} />);
    expect(screen.getByText("Upstream request identifier")).toHaveAttribute("tabindex", "0");
    expect(screen.getByText("req_011Cg1rpXo2L5DAnHsAAaHg2").parentElement).toHaveAttribute("tabindex", "0");
    spy.mockRestore();
    vi.unstubAllGlobals();
  });
});
