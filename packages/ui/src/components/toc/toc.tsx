import { forwardRef, useEffect, useId, useRef, useState } from "react";
import { cn } from "../../utils/cn.js";
import { useUiText } from "../../i18n/context.js";
import { markFadeY } from "../../hooks/use-scroll-fade.js";
import { observeResize } from "../../utils/observe-resize.js";
import { DISCLOSURE_TRIGGER, DisclosureChevron } from "../collapsible/disclosure.js";

export const KAESO_TABLE_OF_CONTENTS_VARIANTS = {
  state: {
    default: { classes: "text-fg-secondary hover:bg-fill-1 hover:text-fg active:bg-fill-2", description: "A heading elsewhere on the page" },
    active: {
      classes: "bg-fill-2 text-fg hover:bg-fill-3 active:bg-fill-3",
      description: "The heading being read, filled like the page one is on in a sidebar (forced colours outline it)",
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
// As far as scroll-fade-y fades an edge.
const FADE = 16;

function namedByAddress(): string {
  try {
    return decodeURIComponent(location.hash.slice(1));
  } catch {
    return "";
  }
}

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
      const end = scroller.scrollTop + scroller.clientHeight >= scroller.scrollHeight - 2;
      if (end && scroller.scrollTop > 0) id = headings.at(-1)?.id ?? id;
      // A heading one was led to stays the one being read while it is still there: a short section leaves the next heading
      // over the line as well, and at the page's end it can't come up to the line at all.
      const address = namedByAddress();
      const named = headings.find((h) => h.id === address);
      const at = named?.getBoundingClientRect().top ?? -Infinity;
      if (named && at >= view.top - 1 && at <= (end ? view.top + view.height : line)) id = named.id;
      setSeen(id);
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
  // A list taller than the window scrolls by itself; the heading being read stays inside it, clear of the faded edge and
  // with the one beside it, without moving the page.
  useEffect(() => {
    const ul = list.current;
    const row = ul?.querySelector<HTMLElement>("[aria-current]")?.parentElement;
    if (!ul || !row || ul.scrollHeight <= ul.clientHeight) return;
    const top = row.offsetTop - ul.offsetTop;
    const bottom = top + row.offsetHeight;
    if (top < ul.scrollTop + FADE) ul.scrollTop = top - row.offsetHeight;
    else if (bottom > ul.scrollTop + ul.clientHeight - FADE) ul.scrollTop = bottom + row.offsetHeight - ul.clientHeight;
  }, [current]);
  useEffect(() => {
    const ul = list.current;
    if (!ul || collapsible) return;
    const mark = () => markFadeY(ul);
    mark();
    ul.addEventListener("scroll", mark, { passive: true });
    const stop = observeResize([ul], mark);
    return () => {
      ul.removeEventListener("scroll", mark);
      stop();
    };
  }, [items, collapsible]);
  const rows = (
    <ul ref={list} className={cn("-mx-8 flex flex-col gap-1", !collapsible && "min-h-0 overflow-y-auto scroll-fade-y scrollbar-quiet")}>
      {items.map((i) => {
        const on = i.id === current;
        return (
          <li key={i.id} className="shrink-0">
            <a
              href={`#${i.id}`}
              aria-current={on ? "location" : undefined}
              onClick={(e) => {
                if (!(e.metaKey || e.ctrlKey || e.shiftKey || e.altKey)) setSeen(i.id);
              }}
              className={cn(
                "flex items-center rounded-sidebar px-8 py-5 text-body transition-control focus-ring-inset coarse:min-h-44 phone:text-touch",
                i.depth && "ps-20",
                KAESO_TABLE_OF_CONTENTS_VARIANTS.state[on ? "active" : "default"].classes,
              )}
            >
              <span className="min-w-0 wrap-break-word">{i.label}</span>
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
            "-mx-8 min-h-40 w-auto rounded-sidebar px-8 text-body font-medium text-fg hover:bg-fill-1 active:bg-fill-2 coarse:min-h-44 phone:text-touch",
          )}
        >
          <span className="min-w-0 flex-1">{title}</span>
          <DisclosureChevron />
        </button>
        {open && (
          // As a sidebar's group, the rows take their height at once and fade in.
          <div id={listId} className="collapse-motion pb-4 starting:opacity-0">
            {rows}
          </div>
        )}
      </nav>
    );
  return (
    <nav ref={ref} aria-label={title} className={cn("flex toc-limits flex-col", className)}>
      <span className="shrink-0 pb-6 text-body font-medium text-fg phone:text-touch">{title}</span>
      {rows}
    </nav>
  );
});
TableOfContents.displayName = "TableOfContents";
