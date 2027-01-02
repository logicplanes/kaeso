import { describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { createRef, type CSSProperties } from "react";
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

  it("goes on where the one before it was, in the same breath, instead of leaving the place empty for its delay again", () => {
    vi.useFakeTimers();
    try {
      const delay = (el: Element | null) => (el as HTMLElement).style.getPropertyValue("--k-skeleton-delay");
      const { container, rerender, unmount } = render(<Skeleton key="page" />);
      expect(delay(container.firstElementChild)).toBe("");
      act(() => vi.advanceTimersByTime(150));
      fireEvent.animationStart(container.firstElementChild!);
      act(() => vi.advanceTimersByTime(400));
      rerender(<Skeleton key="sheet" shape="fields" />);
      expect(delay(container.firstElementChild)).toBe("-400ms");
      act(() => vi.advanceTimersByTime(100));
      rerender(<Skeleton key="body" lines={2} />);
      expect(delay(container.firstElementChild), "a third one still counts from the first").toBe("-500ms");
      // Still by the timers of this test: the next one starts them at nought again.
      unmount();
    } finally {
      vi.useRealTimers();
    }
  });

  it("goes on from the moment one was given by the app, such as that of a shape the page had before its code came", () => {
    vi.useFakeTimers();
    try {
      act(() => vi.advanceTimersByTime(3000));
      const { container, rerender, unmount } = render(<Skeleton key="page" style={{ "--k-skeleton-delay": "-700ms" } as CSSProperties} />);
      // As a browser says it: no more than the 260 ms in which a skeleton comes.
      fireEvent.animationStart(container.firstElementChild!, { elapsedTime: 0.26 });
      act(() => vi.advanceTimersByTime(300));
      rerender(<Skeleton key="part" />);
      expect((container.firstElementChild as HTMLElement).style.getPropertyValue("--k-skeleton-delay")).toBe("-1000ms");
      unmount();
    } finally {
      vi.useRealTimers();
    }
  });

  it("waits its delay after one nobody saw, and after one that is long gone", () => {
    vi.useFakeTimers();
    try {
      const delay = (el: Element | null) => (el as HTMLElement).style.getPropertyValue("--k-skeleton-delay");
      act(() => vi.advanceTimersByTime(5000));
      const { container, rerender } = render(<Skeleton key="unseen" />);
      rerender(<Skeleton key="next" />);
      expect(delay(container.firstElementChild)).toBe("");
      fireEvent.animationStart(container.firstElementChild!);
      rerender(<p>Loaded</p>);
      act(() => vi.advanceTimersByTime(1000));
      rerender(<Skeleton key="later" />);
      expect(delay(container.firstElementChild)).toBe("");
    } finally {
      vi.useRealTimers();
    }
  });

  it("hands its element to a ref all the same", () => {
    const ref = createRef<HTMLDivElement>();
    const { container, unmount } = render(<Skeleton ref={ref} shape="line" />);
    expect(ref.current).toBe(container.firstElementChild);
    unmount();
    expect(ref.current).toBeNull();
  });

  it("takes a share of the words' own colour, more for a line than for a plate", () => {
    const { container } = render(
      <>
        <Skeleton shape="line" />
        <Skeleton shape="word" />
        <Skeleton text="Name" />
        <Skeleton />
        <Skeleton shape="control" />
        <Skeleton shape="circle" />
      </>,
    );
    for (const shape of container.children) expect(shape).toHaveClass("skeleton-tone");
    expect([...container.children].map((e) => e.classList.contains("skeleton-plate"))).toEqual([false, false, false, true, true, true]);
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
  it("draw a known text unseen from its attribute, with a whole bar on each of its lines, lower than the line and none the higher", () => {
    expect(css).toMatch(
      /@utility skeleton-text \{\s*font-size: calc\(1em \* 5 \/ 7\);\s*line-height: 0;\s*-webkit-box-decoration-break: clone;\s*box-decoration-break: clone;\s*&::before \{\s*content: attr\(data-text\);\s*font-size: 1\.4em;\s*visibility: hidden;/,
    );
  });
  it("keeps the shape's place unseen for the skeleton delay, then comes gently and breathes, so a load faster than that shows nothing", () => {
    expect(css).toMatch(
      /@utility animate-skeleton \{\s*animation:\s*k-hidden var\(--k-duration-sheet\) var\(--k-ease-pulse\) var\(--k-skeleton-delay\) backwards,\s*k-pulse var\(--k-skeleton-duration\) var\(--k-ease-pulse\) calc\(var\(--k-skeleton-delay\) \+ var\(--k-duration-sheet\)\) infinite;/,
    );
  });
});
