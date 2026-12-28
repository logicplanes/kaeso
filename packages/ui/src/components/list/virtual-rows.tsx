import { useLayoutEffect, useRef, type ReactNode, type RefObject } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { usePrinting } from "../../hooks/use-printing.js";
import { useScrollMargin } from "../../hooks/use-scroll-margin.js";

export interface VirtualRowsProps {
  count: number;
  estimateSize: (index: number) => number;
  getScrollElement: () => HTMLElement | null;
  scrollTo: RefObject<((index: number) => void) | null>;
  row: (index: number) => ReactNode;
  measure?: boolean | undefined;
  /** What the rows' heights depend on besides the row itself; when it changes, what was measured before no longer counts. */
  sizes?: string | undefined;
}

export function VirtualRows({ count, estimateSize, getScrollElement, scrollTo, row, measure, sizes }: VirtualRowsProps) {
  const body = useRef<HTMLDivElement | null>(null);
  const scrollMargin = useScrollMargin(body, getScrollElement, count);
  const virtualizer = useVirtualizer({
    count,
    getScrollElement,
    estimateSize,
    overscan: 12,
    scrollMargin,
    indexAttribute: "data-v-index",
    // A row taller than estimated changes the body's height; within the observer's own turn the browser reports that as a loop.
    useAnimationFrameWithResizeObserver: true,
    // A list that grows past virtualizeAbove is often scrolled already: start from there, not from the top.
    initialOffset: () => getScrollElement()?.scrollTop ?? 0,
  });
  useLayoutEffect(() => {
    scrollTo.current = (index) => virtualizer.scrollToIndex(index, { align: "auto" });
    return () => {
      scrollTo.current = null;
    };
  }, [virtualizer, scrollTo]);
  const measured = useRef(sizes);
  useLayoutEffect(() => {
    if (measured.current === sizes) return;
    measured.current = sizes;
    virtualizer.measure();
  }, [virtualizer, sizes]);
  const printing = usePrinting();
  if (printing)
    return (
      <div ref={body} role="presentation">
        {Array.from({ length: count }, (_, i) => (
          <div key={i} role="presentation">
            {row(i)}
          </div>
        ))}
      </div>
    );
  return (
    <div ref={body} role="presentation" className="relative w-full" style={{ height: virtualizer.getTotalSize() }}>
      {virtualizer.getVirtualItems().map((v) => (
        <div
          key={v.key}
          {...(measure ? { ref: virtualizer.measureElement, "data-v-index": v.index } : {})}
          role="presentation"
          className="absolute top-0 left-0 w-full"
          style={{ transform: `translateY(${Math.round(v.start - scrollMargin)}px)` }}
        >
          {row(v.index)}
        </div>
      ))}
    </div>
  );
}
