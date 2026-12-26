import { forwardRef, useEffect, useLayoutEffect, useRef, type CSSProperties, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { useInDialog } from "../../utils/inset.js";
import { Skeleton } from "../skeleton/skeleton.js";
import { Empty } from "../empty/empty.js";
import { Button } from "../button/button.js";
import { icons } from "../../icons/vocabulary.js";
import { useUiText } from "../../i18n/context.js";
import { Delta } from "../stat/delta.js";
import type { Change } from "./dashboard.js";
import { SwapValue, textOf } from "./swap-value.js";

export interface RankItem {
  id: string;
  label: ReactNode;
  value?: ReactNode | undefined;
  /** Draws the row's share of the largest row as a quiet plate behind its words; leave it out for a plain row. */
  share?: number | undefined;
  secondary?: ReactNode | undefined;
  /** The row's change against the previous period, in a column of its own; a word such as "New" where there is nothing to compare with. */
  change?: Change | string | undefined;
  /** `false` keeps this row plain text in a list whose rows open something. */
  opens?: boolean | undefined;
}

const SKELETON_WIDTHS = ["w-160", "w-120", "w-140", "w-96", "w-112"];

export const RankList = forwardRef<
  HTMLOListElement,
  {
    items: RankItem[];
    loading?: boolean | undefined;
    rows?: number | undefined;
    fill?: boolean | undefined;
    empty?: ReactNode | undefined;
    error?: ReactNode | undefined;
    onRetry?: (() => void) | undefined;
    onOpen?: ((id: string) => void) | undefined;
    "aria-label": string;
    className?: string | undefined;
  }
>(function RankList({ items, loading, rows = 5, fill, empty, error, onRetry, onOpen, "aria-label": ariaLabel, className }, ref) {
  const t = useUiText();
  // In a dialog its words stand under the title, as in a cell under the cell's; the rows' plates reach out beside them.
  const outset = useInDialog() && "-mx-12 foot:mx-0";
  const list = useRef<HTMLOListElement | null>(null);
  const tops = useRef(new Map<string, number>());
  const seen = useRef<Set<string> | null>(null);
  const arrived = useRef(new Set<string>());
  if (seen.current) for (const i of items) if (!seen.current.has(i.id)) arrived.current.add(i.id);
  const order = items.map((i) => i.id).join("|");
  useEffect(() => {
    if (!loading) seen.current = new Set(items.map((i) => i.id));
  });
  useLayoutEffect(() => {
    const el = list.current;
    if (!el) return;
    const rowsNow = [...el.querySelectorAll<HTMLElement>(":scope > li[data-id]")];
    const before = tops.current;
    const next = new Map(rowsNow.map((r) => [r.dataset.id!, r.offsetTop]));
    tops.current = next;
    if (before.size === 0 || typeof matchMedia === "undefined" || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const moved = rowsNow.filter((r) => before.has(r.dataset.id!) && before.get(r.dataset.id!) !== r.offsetTop);
    for (const r of moved) {
      r.style.transition = "none";
      r.style.translate = `0 ${before.get(r.dataset.id!)! - r.offsetTop}px`;
    }
    if (!moved.length) return;
    void el.offsetHeight;
    for (const r of moved) {
      r.style.transition = "translate var(--k-duration-chart) var(--k-ease-move)";
      r.style.translate = "";
    }
  }, [order]);
  if (loading)
    return (
      <ol ref={ref} aria-label={ariaLabel} aria-busy className={cn("flex flex-col gap-2", outset, className)}>
        {Array.from({ length: rows }, (_, i) => (
          <li key={i} className={cn("flex h-36 items-center justify-between gap-12 px-12 foot:h-44 foot:px-0", onOpen && "coarse:h-44")}>
            <Skeleton shape="line" className={SKELETON_WIDTHS[i % SKELETON_WIDTHS.length]} />
            <Skeleton shape="line" className="w-48" />
          </li>
        ))}
      </ol>
    );
  if (error && !loading && items.length === 0)
    return (
      <div className="px-12">
        <Empty
          size="sm"
          tone="error"
          title={typeof error === "string" ? error : t("rankList.loadFailed", "Couldn't load these rows")}
          actions={
            onRetry && (
              <Button size="sm" leadingIcon={icons.retry} onClick={() => onRetry()}>
                {t("rankList.tryAgain", "Try again")}
              </Button>
            )
          }
        />
      </div>
    );
  // A list that loads keeps the room of its rows whatever it holds, so emptying or a short list moves nothing under it.
  const spare = (shown: number) =>
    loading !== undefined && !fill && shown < rows ? (
      <div aria-hidden className="mt-2 flex flex-col gap-2">
        {Array.from({ length: rows - shown }, (_, i) => (
          <div key={i} className={cn("h-36", onOpen && "coarse:h-44")} />
        ))}
      </div>
    ) : null;
  // An empty list keeps the room of its rows too: faint, still bars, with its sentence in the middle row's place.
  if (items.length === 0)
    return (
      <div className="flex flex-col gap-2">
        {Array.from({ length: rows }, (_, i) =>
          i === rows >> 1 ? (
            <p
              key={i}
              className={cn(
                "flex min-h-36 items-center justify-center px-12 text-center text-small text-pretty text-fg-secondary",
                onOpen && "coarse:min-h-44",
              )}
            >
              {empty}
            </p>
          ) : (
            <div
              key={i}
              aria-hidden
              className={cn("flex h-36 items-center justify-between gap-12 px-12", onOpen && "coarse:h-44")}
              style={{ opacity: (rows - i) / rows }}
            >
              <span className={cn("h-8 rounded-bar bg-fill-2", SKELETON_WIDTHS[i % SKELETON_WIDTHS.length])} />
              <span className="h-8 w-40 rounded-bar bg-fill-2" />
            </div>
          ),
        )}
      </div>
    );
  const max = Math.max(...items.map((i) => i.share ?? 0), 0);
  const changes = items.some((i) => i.change !== undefined);
  // A column as wide as its longest text, up to the width it has on a larger screen: on a phone the rest is the names' room.
  const snug = (most: number, column: "secondary" | "value") => `min(${most}px, ${Math.max(...items.map((i) => textOf(i[column]).length)) || most}ch)`;
  const shown = (
    <ol
      ref={(el) => {
        list.current = el;
        if (typeof ref === "function") ref(el);
        else if (ref) ref.current = el;
      }}
      aria-label={ariaLabel}
      className={cn("flex flex-col gap-2", outset, fill && "flex-1", className)}
      style={{ "--k-rank-note": snug(56, "secondary"), "--k-rank-value": snug(64, "value") } as CSSProperties}
    >
      {items.map((item) => {
        const body = (
          <>
            {item.share !== undefined && max > 0 && (
              <span aria-hidden className="rank-share -z-1">
                <span className="width-motion" style={{ width: `${item.share > 0 ? Math.max(1, (item.share / max) * 100) : 0}%` }} />
              </span>
            )}
            <span className="relative flex min-w-0 flex-1 items-center gap-8 text-body text-fg">{item.label}</span>
            {item.secondary !== undefined && (
              <span
                className={cn("relative min-w-56 shrink-0 text-right text-small text-fg-tertiary tabular foot:min-w-(--k-rank-note)", changes && "foot:hidden")}
              >
                {item.secondary}
              </span>
            )}
            {changes && (
              <span className="relative min-w-48 shrink-0 text-right text-small text-fg-tertiary tabular">
                {typeof item.change === "object" ? <Delta {...item.change} /> : item.change}
              </span>
            )}
            {item.value !== undefined && (
              <SwapValue
                text={textOf(item.value)}
                className="relative min-w-64 shrink-0 justify-end text-right text-body font-medium text-fg tabular foot:min-w-(--k-rank-value)"
              >
                {item.value}
              </SwapValue>
            )}
          </>
        );
        // The plate lies under the row's own outline, or a full one hides the ring of the row the keyboard is on.
        const row = cn(
          "relative isolate flex w-full min-w-0 items-center gap-12 rounded-cell-lg px-12 foot:gap-8 foot:px-0",
          fill ? "h-full foot:min-h-44" : "h-36 foot:h-44",
          onOpen && (fill ? "coarse:min-h-44" : "coarse:h-44"),
        );
        return (
          <li key={item.id} data-id={item.id} className={cn(fill && "flex max-h-56 min-h-36 flex-1", arrived.current.has(item.id) && "value-swap-in")}>
            {onOpen && item.opens !== false ? (
              <button
                type="button"
                onClick={() => onOpen(item.id)}
                className={cn(row, "cursor-pointer text-left transition-control hover:bg-item-hover focus-ring-inset")}
              >
                {body}
              </button>
            ) : (
              <div className={row}>{body}</div>
            )}
          </li>
        );
      })}
    </ol>
  );
  const kept = spare(items.length);
  return kept ? (
    <>
      {shown}
      {kept}
    </>
  ) : (
    shown
  );
});
RankList.displayName = "RankList";
