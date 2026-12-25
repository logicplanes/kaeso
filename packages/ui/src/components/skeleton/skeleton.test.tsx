import { describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { Skeleton } from "./skeleton.js";

describe("Skeleton", () => {
  it("is hidden from assistive technology and keeps an outline in forced colours, where its fill disappears", () => {
    const { container } = render(
      <>
        <Skeleton shape="line" />
        <Skeleton lines={2} />
      </>,
    );
    const shapes = container.querySelectorAll(".animate-skeleton");
    expect(shapes).toHaveLength(3);
    for (const s of shapes) expect(s).toHaveClass("forced-colors:outline");
    expect(container.firstElementChild).toHaveAttribute("aria-hidden", "true");
  });

  it("keeps a trend line's 48px while its numbers load, so the cell doesn't grow when the line draws", () => {
    const { container } = render(<Skeleton shape="trend" />);
    expect(container.firstElementChild).toHaveClass("h-48", "rounded-well");
  });

  it("stands inside a line of text as an inline span, so a heading or a paragraph keeps its height and stays valid HTML", () => {
    const { container } = render(
      <p>
        <Skeleton shape="word" className="w-80" />
      </p>,
    );
    const word = container.querySelector("p > span");
    expect(word).toHaveClass("inline-block", "align-middle", "w-80");
    expect(word).toHaveAttribute("aria-hidden", "true");
  });

  it("draws a known text as bars that break where it will, and lets nobody find it before it is there", () => {
    const { container } = render(
      <p>
        <Skeleton text="Keeps request and reply bodies." />
      </p>,
    );
    const text = container.querySelector("p > span");
    expect(text).toHaveAttribute("data-text", "Keeps request and reply bodies.");
    expect(text).toHaveAttribute("aria-hidden", "true");
    expect(text).toHaveClass("skeleton-text", "animate-skeleton");
    expect(text).toBeEmptyDOMElement();
    expect(screen.queryByText("Keeps request and reply bodies.")).not.toBeInTheDocument();
  });

  it("stands in for a sheet's label and value pairs in KeyValue's columns, five unless told", () => {
    const { container, rerender } = render(<Skeleton shape="fields" />);
    const root = container.firstElementChild!;
    expect(root).toHaveAttribute("aria-hidden");
    expect(root).toHaveClass("grid-cols-kv");
    expect(root.querySelectorAll(".rounded-bar")).toHaveLength(10);
    rerender(<Skeleton shape="fields" lines={3} />);
    expect(container.firstElementChild!.querySelectorAll(".rounded-bar")).toHaveLength(6);
  });

  it("speaks for a skeleton that stands alone, through a polite status that is in the page before its words and never busy", () => {
    vi.useFakeTimers();
    try {
      const { container, rerender } = render(<Skeleton shape="fields" announce />);
      const status = screen.getByRole("status");
      expect(container.firstElementChild, "the shapes stay hidden").toHaveAttribute("aria-hidden", "true");
      expect(status).not.toHaveAttribute("aria-busy");
      expect(status).toHaveClass("sr-only");
      expect(status, "a load faster than 300 ms says nothing").toHaveTextContent(/^$/);
      act(() => vi.advanceTimersByTime(300));
      expect(status).toHaveTextContent("Loading");
      rerender(<Skeleton shape="fields" announce="Loading the limits" />);
      expect(status).toHaveTextContent("Loading the limits");
      rerender(<Skeleton shape="line" />);
      expect(screen.queryByRole("status")).not.toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it("says nothing when the load ends before 300 ms", () => {
    vi.useFakeTimers();
    try {
      const { rerender } = render(<Skeleton shape="fields" announce />);
      act(() => vi.advanceTimersByTime(299));
      expect(screen.getByRole("status")).toHaveTextContent(/^$/);
      rerender(<p>Loaded</p>);
      act(() => vi.advanceTimersByTime(1000));
      expect(screen.queryByRole("status")).not.toBeInTheDocument();
      expect(screen.queryByText("Loading")).not.toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it("speaks next to a word inside a line of text without leaving the line", () => {
    const { container } = render(
      <p>
        <Skeleton shape="word" announce />
      </p>,
    );
    expect(container.querySelector("p > span[aria-hidden]")).toBeInTheDocument();
    expect(container.querySelector("p > span[role=status]")).toBeInTheDocument();
  });
});

describe("the skeleton's styles", () => {
  const css = readFileSync(join(__dirname, "../../styles/kaeso.css"), "utf8");
  it("draw a known text unseen from its attribute, with a whole bar on each of its lines", () => {
    expect(css).toMatch(
      /@utility skeleton-text \{\s*color: transparent;\s*-webkit-box-decoration-break: clone;\s*box-decoration-break: clone;\s*&::before \{\s*content: attr\(data-text\);/,
    );
  });
  it("keeps the shape's place unseen for the skeleton delay, then breathes, so a load faster than that shows nothing", () => {
    expect(css).toMatch(
      /@utility animate-skeleton \{\s*animation:\s*k-hidden 1ms var\(--k-skeleton-delay\) backwards,\s*k-pulse var\(--k-skeleton-duration\) var\(--k-ease-pulse\) var\(--k-skeleton-delay\) infinite;/,
    );
  });
});
