import { forwardRef, useRef, useState, type PointerEvent } from "react";
import { width as widths } from "@logicplanes/kaeso-tokens";
import { cn } from "../../utils/cn.js";
import { useLayoutWidth } from "../../hooks/use-layout-width.js";
import { useUiText } from "../../i18n/context.js";
import { useFormatters } from "../../i18n/formatters.js";
import { Skeleton } from "../skeleton/skeleton.js";
import { Text } from "../text/text.js";
import { TruncatedText } from "../text/truncated.js";
import {
  AXIS,
  ChartLive,
  ChartTooltip,
  labelWidth,
  seriesColors,
  Swatch,
  TOKEN_KIND_ORDER,
  tokenKindColor,
  tokenKindLabel,
  useChartKeys,
  useChartPointer,
  useTweened,
  type TokenKind,
} from "./core.js";
import { edgeColor } from "./marks.js";
import { wholeShares } from "./shares.js";

export interface Slice {
  id: string;
  label: string;
  value: number;
  color?: string | undefined;
}

export const KAESO_SHARE_BAR_VARIANTS = {
  size: { md: { classes: "h-8", description: "One 8px bar (default)" } },
} as const;
export const KAESO_SHARE_BAR_DEFAULT_VARIANTS = { size: "md" } as const;

interface ShareBarBase {
  /** Writes a part's value; under the pointer and for screen readers always, and in the legend unless `formatShort` does. */
  formatValue?: ((v: number) => string) | undefined;
  /** Writes the values of the legend shorter, such as 60.4M for 60,376,025. */
  formatShort?: ((v: number) => string) | undefined;
  legend?: boolean | undefined;
  loading?: boolean | undefined;
  entries?: number | undefined;
  names?: string[] | undefined;
  className?: string | undefined;
}

export type ShareBarProps = ShareBarBase &
  (
    | { slices: Slice[]; tokens?: undefined; "aria-label": string }
    | {
        slices?: undefined;
        /** In place of `slices`, the kinds of tokens by count, each always in its own colour. */
        tokens: Partial<Record<TokenKind, number>>;
        "aria-label"?: string | undefined;
      }
  );

const SWATCH_ROOM = 18;
const COLUMN_GAP = 16;
// The gap before it and the widest share, ">99%" with a language's space.
const SHARE_ROOM = 6 + 38;
const nameWidth = (text: string) => (labelWidth(text) * 13) / AXIS.label.fontSize;
const figureWidth = (text: string) => (labelWidth(text) * 14) / AXIS.label.fontSize;
const NAME_WIDTHS = ["w-120", "w-96", "w-140", "w-80"];
const total = (values: number[]) => values.reduce((a, v) => a + v, 0);

export const ShareBar = forwardRef<HTMLDivElement, ShareBarProps>(function ShareBar(
  { slices, tokens, formatValue: chosenFormat, formatShort: chosenShort, legend = true, loading, entries, names, className, "aria-label": ariaLabel },
  ref,
) {
  const t = useUiText();
  const f = useFormatters();
  const formatValue = chosenFormat ?? f.formatNumber;
  const formatShort = chosenShort ?? (tokens && !chosenFormat ? f.formatTokens : undefined);
  const label = ariaLabel ?? t("shareBar.tokens", "Tokens");
  const parts: Slice[] = tokens
    ? TOKEN_KIND_ORDER.filter((k) => tokens[k] !== undefined).map((k) => ({
        id: k,
        label: tokenKindLabel(k, t),
        value: tokens[k] ?? 0,
        color: tokenKindColor(k),
      }))
    : (slices ?? []);
  const palette = seriesColors(
    parts.filter((s) => !s.color).map((s) => s.id),
    false,
    parts.flatMap((s) => (s.color ? [s.color] : [])),
  );
  const color = (s: Slice) => s.color ?? palette.get(s.id)!;
  const values = parts.map((s) => Math.max(0, s.value));
  const sum = total(values);
  const shares = wholeShares(values, f);
  const written = parts.map((s) => (formatShort ?? formatValue)(s.value));
  const drawn = useTweened(values, !!loading);
  const used = parts.map((_, i) => i).filter((i) => values[i]! > 0);

  const root = useRef<HTMLDivElement | null>(null);
  const bar = useRef<HTMLDivElement | null>(null);
  const width = useLayoutWidth(root);
  const [hover, setHover] = useState<number | null>(null);
  const pointer = useChartPointer(() => setHover(null));
  const keys = useChartKeys(loading ? 0 : used.length, { start: 0 });
  const pointed = loading ? undefined : (hover ?? (keys.index === null ? undefined : used[keys.index]));
  const active = pointed !== undefined && values[pointed]! > 0 ? pointed : undefined;

  // A part of a few pixels is what one means a little beside it, too.
  const nearest = (e: PointerEvent<HTMLElement>) => {
    const away = [...(bar.current?.children ?? [])].map((el) => {
      const r = el.getBoundingClientRect();
      const beside = Math.max(0, r.left - e.clientX, e.clientX - r.right);
      return r.width < 8 ? Math.abs(e.clientX - (r.left + r.right) / 2) - 6 : beside;
    });
    const part = used[away.indexOf(Math.min(...away))];
    if (part !== undefined) setHover(part);
  };

  // The legend stands in columns on one line where there is room for all of them, else as rows with their figures at the end.
  // While the parts load, the names they may have decide, so the legend keeps its form when they come.
  const count = Math.max(1, parts.length, entries ?? 0);
  const maybe = new Set([...(entries === undefined ? [] : (names ?? [])), ...(loading && !tokens ? [] : parts.map((s) => s.label))]);
  const longest = [...maybe]
    .map(nameWidth)
    .sort((a, b) => b - a)
    .slice(0, count);
  const room = width === null ? Infinity : width - count * SWATCH_ROOM - (count - 1) * COLUMN_GAP;
  const takes = (more: number) => total(parts.map((s, i) => Math.max(nameWidth(s.label), figureWidth(written[i]!) + (values[i]! > 0 ? more : 0))));
  const alone = Math.max(total(longest), loading ? 0 : takes(0));
  const beside = Math.max(alone, takes(SHARE_ROOM));
  const columns = (width === null || width >= widths.chartLegend) && alone <= room;
  const both = !columns || (!loading && beside <= room);
  const gap = COLUMN_GAP + Math.min(COLUMN_GAP, (room - (both ? beside : alone)) / Math.max(1, count - 1));
  // Where the legend says it all already, the others fade in it too and nothing covers what stands over the bar.
  const says = !legend || !!formatShort || !both;

  const named = sum > 0 ? used : parts.map((_, i) => i);
  const summary = t("shareBar.summary", "{label}: {shares}", {
    label,
    shares: named.length
      ? named
          .map((i) => t("shareBar.valueShare", "{label} {value} ({share})", { label: parts[i]!.label, value: formatValue(parts[i]!.value), share: shares[i]! }))
          .join(t("shareBar.listSeparator", ", "))
      : t("chartFrame.noData", "No data for this period"),
  });
  const before = active === undefined ? 0 : total(values.slice(0, active)) / sum;
  const rows = loading && !tokens ? Array.from({ length: entries ?? 3 }, () => undefined) : parts;

  return (
    <div
      ref={(el) => {
        root.current = el;
        if (typeof ref === "function") ref(el);
        else if (ref) ref.current = el;
      }}
      aria-busy={loading || undefined}
      className={cn("flex flex-col gap-12", className)}
    >
      {loading ? (
        <Skeleton className="h-8 rounded-bar" />
      ) : (
        <div className="relative tap-target" {...(sum > 0 ? pointer<HTMLElement>(nearest) : {})}>
          <div
            ref={bar}
            role="img"
            aria-label={summary}
            {...(sum > 0 ? keys.props : {})}
            className={cn(
              "flex h-8 w-full gap-2 overflow-hidden rounded-bar focus-ring",
              sum === 0 && "bar-track forced-colors:outline forced-colors:-outline-offset-1",
            )}
          >
            {used.map((i) => {
              const fill = color(parts[i]!);
              const edge = edgeColor(fill);
              return (
                <span
                  key={parts[i]!.id}
                  className={cn("h-full min-w-2 data-mark opacity-motion", active !== undefined && active !== i && "opacity-40")}
                  style={{
                    width: `${((drawn[i] ?? 0) / (total(drawn) || 1)) * 100}%`,
                    background: fill,
                    ...(edge ? { boxShadow: `inset 0 0 0 1px ${edge}` } : {}),
                  }}
                />
              );
            })}
          </div>
          {says && active !== undefined && (
            <ChartTooltip
              over="clear"
              visible
              x={(before + values[active]! / sum) * (width ?? 0)}
              xLeft={before * (width ?? 0)}
              y={0}
              width={width ?? 0}
              rows={[
                {
                  id: parts[active]!.id,
                  label: parts[active]!.label,
                  color: color(parts[active]!),
                  value: formatValue(parts[active]!.value),
                  share: shares[active],
                },
              ]}
            />
          )}
          <ChartLive>
            {hover === null && active !== undefined
              ? t("shareBar.valueShare", "{label} {value} ({share})", {
                  label: parts[active]!.label,
                  value: formatValue(parts[active]!.value),
                  share: shares[active]!,
                })
              : null}
          </ChartLive>
        </div>
      )}
      {legend && rows.length === 0 && (
        <Text variant="small" tone="secondary">
          {t("chartFrame.noData", "No data for this period")}
        </Text>
      )}
      {legend && rows.length > 0 && (
        <ul
          aria-label={t("chartLegend.label", "Legend")}
          aria-hidden={(loading && !tokens) || undefined}
          className={columns ? "flex" : "grid gap-x-12"}
          style={columns ? { columnGap: gap } : { gridTemplateColumns: "minmax(0, 1fr) auto auto", gridTemplateRows: `repeat(${count}, var(--spacing-28))` }}
        >
          {rows.map((s, i) => {
            const value = s && !loading ? written[i] : <Skeleton shape="word" className="w-40" />;
            const share = !loading && both && values[i]! > 0 && <span className="text-small whitespace-nowrap text-fg-secondary tabular">{shares[i]}</span>;
            const figure = (
              <span className={cn("whitespace-nowrap tabular", !loading && !values[i] ? "text-fg-secondary" : "font-medium text-fg")}>{value}</span>
            );
            const name = (
              <span className={cn("flex min-w-0 items-center gap-8 text-small", columns ? "text-fg-secondary" : "text-fg")}>
                {s ? <Swatch color={color(s)} /> : <Skeleton className="size-10 shrink-0 rounded-bar" />}
                {s ? <TruncatedText className="min-w-0">{s.label}</TruncatedText> : <Skeleton shape="line" className={NAME_WIDTHS[i % NAME_WIDTHS.length]} />}
              </span>
            );
            return (
              <li
                key={s?.id ?? i}
                {...(s && !loading && values[i]! > 0 ? pointer<HTMLElement>(() => setHover(i)) : {})}
                className={cn(
                  columns ? "flex min-w-0 flex-col gap-2" : "col-span-full grid grid-cols-subgrid items-center text-small",
                  "opacity-motion",
                  active !== undefined && active !== i && "opacity-50",
                )}
              >
                {name}
                {columns ? (
                  <span className="flex items-baseline gap-6 pl-18 text-body">
                    {figure}
                    {share}
                  </span>
                ) : (
                  <>
                    <span className="text-right">{share}</span>
                    <span className="text-right">{figure}</span>
                  </>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
});
ShareBar.displayName = "ShareBar";
