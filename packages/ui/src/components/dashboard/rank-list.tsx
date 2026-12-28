import { Component, forwardRef, useEffect, useRef, type ComponentType, type CSSProperties, type ReactNode, type RefObject } from "react";
import { cn } from "../../utils/cn.js";
import { useInDialog, useOnPlate } from "../../utils/inset.js";
import { Skeleton } from "../skeleton/skeleton.js";
import { Empty } from "../empty/empty.js";
import { Button } from "../button/button.js";
import { icons } from "../../icons/vocabulary.js";
import { useUiText } from "../../i18n/context.js";
import { useLinkComponent } from "../../utils/link-provider.js";
import { Delta } from "../stat/delta.js";
import { TruncatedText } from "../text/truncated.js";
import type { Change } from "./dashboard.js";
import { SwapValue, textOf } from "./swap-value.js";

export interface RankItem {
  id: string;
  /** Who or what the row counts; plain text ends in an ellipsis where it has no room. */
  label: ReactNode;
  value?: ReactNode | undefined;
  /** Draws the row's share of the largest row as a quiet bar behind its name; leave it out for a plain row. */
  share?: number | undefined;
  secondary?: ReactNode | undefined;
  /** The row's change against the previous period, in a column of its own; a word such as "New" where there is nothing to compare with. */
  change?: Change | string | undefined;
  /** The page the row leads to: the row is a link then, which opens in a new tab too. `onOpen` still hears of it. */
  href?: string | undefined;
  /** `false` keeps this row plain text in a list whose rows open something. */
  opens?: boolean | undefined;
}

export const KAESO_RANK_LIST_VARIANTS = {} as const;
export const KAESO_RANK_LIST_DEFAULT_VARIANTS = {} as const;

const SKELETON_WIDTHS = ["w-160", "w-120", "w-140", "w-96", "w-112"];

const GLIDE = "k-rank-glide";

const ms = (duration: string) => (parseFloat(duration) || 0) * (/\ds\s*$/.test(duration) ? 1000 : 1);

function rowsOf(list: HTMLElement | null) {
  const top = list?.getBoundingClientRect().top ?? 0;
  return [...(list?.querySelectorAll<HTMLElement>(":scope > li[data-id]") ?? [])].map((row) => ({ row, top: row.getBoundingClientRect().top - top }));
}

type Seen = ReadonlyMap<string | undefined, number>;
type GlideProps = { order: string; list: RefObject<HTMLOListElement | null> };

// Glides the rows from where they are seen to their new places. Only a class hears of a change before the page has it, and only
// then can that be read: places kept from the last change are wrong once the rows have grown, or are still on their way.
// Made with the first list, as a class at the top of the module would stay in every bundle.
let glide: ComponentType<GlideProps> | undefined;
const rowGlide = () =>
  (glide ??= class RowGlide extends Component<GlideProps> {
    override getSnapshotBeforeUpdate(last: { order: string }): Seen | null {
      if (last.order === this.props.order) return null;
      return new Map(rowsOf(this.props.list.current).map(({ row, top }) => [row.dataset.id, top]));
    }
    override componentDidUpdate(_props: unknown, _state: unknown, seen: Seen | null) {
      const list = this.props.list.current;
      if (!seen?.size || typeof list?.animate !== "function" || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
      for (const { row } of rowsOf(list)) for (const motion of row.getAnimations()) if (motion.id === GLIDE) motion.cancel();
      const style = getComputedStyle(list);
      const timing = {
        id: GLIDE,
        duration: ms(style.getPropertyValue("--k-duration-chart")),
        easing: style.getPropertyValue("--k-ease-move").trim() || "ease",
        // WebKit shows a row whose glide is over where it began, until the next frame; one that holds its end stays there.
        fill: "forwards",
      } as const;
      for (const { row, top } of rowsOf(list)) {
        const way = (seen.get(row.dataset.id) ?? top) - top;
        if (Math.abs(way) < 1) continue;
        const motion = row.animate({ translate: [`0 ${way}px`, "0 0"] }, timing);
        motion.onfinish = () => motion.cancel();
      }
    }
    override render() {
      return null;
    }
  });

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
  const Link = useLinkComponent();
  // The words stand under the title, in a dialog and a Collapsible as in a phone's page, and the rows reach out beside them.
  const dialog = useInDialog();
  const under = useOnPlate() || dialog;
  const outset = under ? "-mx-12" : "foot:-mx-12";
  const inset = !under && "px-12 foot:px-0";
  const RowGlide = rowGlide();
  const list = useRef<HTMLOListElement | null>(null);
  const seen = useRef<Set<string> | null>(null);
  const arrived = useRef(new Set<string>());
  if (seen.current) for (const i of items) if (!seen.current.has(i.id)) arrived.current.add(i.id);
  const order = items.map((i) => i.id).join("|");
  useEffect(() => {
    if (!loading) seen.current = new Set(items.map((i) => i.id));
  });
  const line = cn("flex min-h-36 coarse:min-h-44", fill && "max-h-56 flex-1");
  const rowList = cn("flex flex-col gap-2", outset, fill && "flex-1", className);
  if (loading)
    return (
      <ol ref={ref} aria-label={ariaLabel} aria-busy className={rowList}>
        {Array.from({ length: rows }, (_, i) => (
          <li key={i} className={cn(line, "items-center justify-between gap-12 px-12")}>
            <Skeleton shape="line" className={SKELETON_WIDTHS[i % SKELETON_WIDTHS.length]} />
            <Skeleton shape="line" className="w-48" />
          </li>
        ))}
      </ol>
    );
  if (error && items.length === 0)
    return (
      <div className={cn(inset)}>
        <Empty
          size="compact"
          className="py-8"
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
  // A list that loads keeps the room of its rows whatever it holds, so an empty or a short one moves nothing under it.
  const kept = loading !== undefined && !fill && Math.max(items.length, 1) < rows && (
    <div aria-hidden className="mt-2 flex flex-col gap-2">
      {Array.from({ length: rows - Math.max(items.length, 1) }, (_, i) => (
        <div key={i} className={line} />
      ))}
    </div>
  );
  if (items.length === 0)
    return (
      <>
        <p className={cn(line, "items-center text-body text-fg-secondary", inset)}>{empty}</p>
        {kept}
      </>
    );
  const max = Math.max(...items.map((i) => i.share ?? 0), 0);
  const changes = items.some((i) => i.change !== undefined);
  const digits = Math.max(...items.map((i) => textOf(i.value).length));
  return (
    <>
      <ol
        ref={(el) => {
          list.current = el;
          if (typeof ref === "function") ref(el);
          else if (ref) ref.current = el;
        }}
        aria-label={ariaLabel}
        className={cn("@container", rowList)}
        // As wide as the longest value, so what stands before the values lines up from row to row.
        style={{ "--k-rank-value": `${digits}ch` } as CSSProperties}
      >
        {items.map((item) => {
          const body = (
            <>
              {item.share !== undefined && max > 0 && (
                // It ends before the figures, so the largest row reads as a bar, not as the chosen one.
                <span aria-hidden className={cn("absolute inset-y-4 start-4 -z-1", changes && item.secondary !== undefined ? "w-1/2" : "w-3/5")}>
                  <span
                    className="block h-full rounded-bar bar-track width-motion"
                    style={{ width: `${item.share > 0 ? Math.max(1, (item.share / max) * 100) : 0}%` }}
                  />
                </span>
              )}
              <span className="flex min-w-0 flex-1 items-center gap-8 text-body text-fg">
                {typeof item.label === "string" ? <TruncatedText className="min-w-0">{item.label}</TruncatedText> : item.label}
              </span>
              {/* Without room for all the figures the name keeps its own: first the share goes, which the bar draws too, then the change. */}
              {item.secondary !== undefined && (
                <span
                  className={cn(
                    "shrink-0 text-end text-small text-fg-secondary tabular",
                    changes ? "@max-ranking:hidden" : item.share !== undefined && "@max-cell-md:hidden",
                  )}
                >
                  {item.secondary}
                </span>
              )}
              {changes && (
                <span className="min-w-48 shrink-0 @max-cell-md:hidden text-end text-small text-fg-secondary tabular">
                  {typeof item.change === "object" ? <Delta {...item.change} className="font-regular" /> : item.change}
                </span>
              )}
              {item.value !== undefined && (
                <SwapValue text={textOf(item.value)} className="min-w-(--k-rank-value) shrink-0 justify-end text-end text-body font-medium text-fg tabular">
                  {item.value}
                </SwapValue>
              )}
            </>
          );
          // The bar lies under the row's own outline, or a full one hides the ring of the row the keyboard is on.
          const row = "relative isolate flex w-full min-w-0 items-center gap-16 rounded-cell-lg px-12 foot:gap-12";
          const leads = cn(row, "cursor-pointer text-start transition-control hover:bg-item-hover active:bg-item-pressed focus-ring-inset");
          const open = onOpen && (() => onOpen(item.id));
          return (
            <li key={item.id} data-id={item.id} className={cn(line, arrived.current.has(item.id) && "value-swap-in")}>
              {item.opens === false || !(item.href || open) ? (
                <div className={row}>{body}</div>
              ) : item.href ? (
                <Link href={item.href} onClick={open} className={leads}>
                  {body}
                </Link>
              ) : (
                <button type="button" onClick={open} className={leads}>
                  {body}
                </button>
              )}
            </li>
          );
        })}
      </ol>
      <RowGlide order={order} list={list} />
      {kept}
    </>
  );
});
RankList.displayName = "RankList";
