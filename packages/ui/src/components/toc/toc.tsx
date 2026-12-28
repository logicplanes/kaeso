import { forwardRef, useEffect, useId, useRef, useState } from "react";
import { cn } from "../../utils/cn.js";
import { useUiText } from "../../i18n/context.js";
import { DISCLOSURE_TRIGGER, DisclosureChevron } from "../collapsible/disclosure.js";

export const KAESO_TABLE_OF_CONTENTS_VARIANTS = {
  state: {
    default: { classes: "text-fg-tertiary hover:text-fg", description: "A heading, faded until it is read or pointed at" },
    active: {
      classes: "text-fg",
      description: "The heading in view, at full strength, its row's hairline drawn in ink (the only line left in forced colours)",
    },
  },
} as const;
export const KAESO_TABLE_OF_CONTENTS_DEFAULT_VARIANTS = { state: "default" } as const;

export interface TocItem {
  id: string;
  label: string;
  depth?: 0 | 1 | undefined;
}

export interface TableOfContentsProps {
  items: TocItem[];
  title?: string | undefined;
  active?: string | undefined;
  collapsible?: boolean | undefined;
  className?: string | undefined;
}

const READING_LINE = 0.3;

function scrollParent(el: HTMLElement): Element {
  for (let parent = el.parentElement; parent; parent = parent.parentElement) {
    if (/(auto|scroll)/.test(getComputedStyle(parent).overflowY) && parent.scrollHeight > parent.clientHeight) return parent;
  }
  return document.scrollingElement ?? document.documentElement;
}

export const TableOfContents = forwardRef<HTMLElement, TableOfContentsProps>(function TableOfContents(
  { items, title: titleProp, active, collapsible = false, className },
  ref,
) {
  const t = useUiText();
  const title = titleProp ?? t("tableOfContents.title", "On this page");
  const [seen, setSeen] = useState(items[0]?.id);
  const list = useRef<HTMLUListElement>(null);
  const [open, setOpen] = useState(false);
  const listId = useId();
  useEffect(() => {
    if (active !== undefined || collapsible) return;
    const headings = items.map((i) => document.getElementById(i.id)).filter((el): el is HTMLElement => el !== null);
    const first = headings[0];
    if (!first) return;
    const scroller = scrollParent(first);
    let frame = 0;
    const pick = () => {
      frame = 0;
      const page = scroller === document.scrollingElement || scroller === document.documentElement;
      const view = page ? { top: 0, height: window.innerHeight } : { top: scroller.getBoundingClientRect().top, height: scroller.clientHeight };
      const line = view.top + view.height * READING_LINE;
      let id = first.id;
      for (const h of headings) if (h.getBoundingClientRect().top <= line) id = h.id;
      const end = scroller.scrollTop > 0 && scroller.scrollTop + scroller.clientHeight >= scroller.scrollHeight - 2;
      setSeen(end ? (headings.at(-1)?.id ?? id) : id);
    };
    const schedule = () => {
      frame ||= requestAnimationFrame(pick);
    };
    pick();
    document.addEventListener("scroll", schedule, { capture: true, passive: true });
    window.addEventListener("resize", schedule);
    return () => {
      cancelAnimationFrame(frame);
      document.removeEventListener("scroll", schedule, { capture: true });
      window.removeEventListener("resize", schedule);
    };
  }, [items, active, collapsible]);
  const current = collapsible ? active : (active ?? seen);
  // A list taller than the window scrolls by itself; the heading in view stays inside it, without moving the page.
  useEffect(() => {
    const ul = list.current;
    const row = ul?.querySelector<HTMLElement>("[aria-current]")?.parentElement;
    if (!ul || !row || ul.scrollHeight <= ul.clientHeight) return;
    const top = row.offsetTop - ul.offsetTop;
    if (top < ul.scrollTop) ul.scrollTop = top;
    else if (top + row.offsetHeight > ul.scrollTop + ul.clientHeight) ul.scrollTop = top + row.offsetHeight - ul.clientHeight;
  }, [current]);
  const rows = (
    <ul ref={list} className={cn("flex flex-col", !collapsible && "-mx-4 -mt-4 min-h-0 overflow-y-auto overscroll-contain p-4 scrollbar-quiet")}>
      {items.map((i, at) => {
        const on = i.id === current;
        return (
          <li key={i.id} className={cn("relative flex shrink-0 hairline-b-strong", i.depth && "ms-12")}>
            {at === 0 && <span aria-hidden className="absolute inset-x-0 top-0 h-1 bg-line" />}
            <span aria-hidden className={cn("absolute inset-x-0 bottom-0 h-1 bg-ink transition-control forced-line", !on && "opacity-0")} />
            <a
              href={`#${i.id}`}
              aria-current={on ? "location" : undefined}
              className={cn(
                "flex min-h-32 w-full items-center rounded-item py-8 pe-8 text-small transition-control focus-ring coarse:min-h-44",
                KAESO_TABLE_OF_CONTENTS_VARIANTS.state[on ? "active" : "default"].classes,
              )}
            >
              {i.label}
            </a>
          </li>
        );
      })}
    </ul>
  );
  if (collapsible)
    return (
      <nav ref={ref} aria-label={title} className={cn("flex flex-col", className)}>
        <button
          type="button"
          aria-expanded={open}
          aria-controls={open ? listId : undefined}
          onClick={() => setOpen(!open)}
          className={cn(
            DISCLOSURE_TRIGGER,
            "-mx-12 min-h-40 w-auto text-small font-medium text-fg-secondary hover:bg-fill-1 hover:text-fg active:bg-fill-2 coarse:min-h-44",
          )}
        >
          <span className="min-w-0 flex-1">{title}</span>
          <DisclosureChevron />
        </button>
        {open && (
          // As a sidebar's group, the rows take their height at once and fade in.
          <div id={listId} className="collapse-motion py-4 starting:opacity-0">
            {rows}
          </div>
        )}
      </nav>
    );
  return (
    <nav ref={ref} aria-label={title} className={cn("flex toc-limits flex-col", className)}>
      <span className="shrink-0 pb-8 text-small font-medium text-fg-secondary">{title}</span>
      {rows}
    </nav>
  );
});
TableOfContents.displayName = "TableOfContents";
