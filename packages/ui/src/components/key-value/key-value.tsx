import { forwardRef, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { CopyButton } from "../copy-button/copy-button.js";
import { TruncatedText } from "../text/truncated.js";

export const KAESO_KEY_VALUE_VARIANTS = {
  layout: {
    columns: {
      classes: "grid h-fit grid-cols-kv content-start gap-x-16",
      description: "Label and value side by side; the values of every list in a sheet start on one edge (default)",
    },
    stacked: { classes: "flex flex-col", description: "Label above value, for a column too narrow for two" },
    grid: {
      classes: "grid h-fit content-start gap-x-32",
      description: "Label above value, in columns: many short facts, two or more to a row",
    },
  },
  columns: {
    2: { classes: "grid-cols-1 @kv:grid-cols-2", description: "Two to a row from 480px; one below (default)" },
    3: { classes: "grid-cols-2 @kv:grid-cols-3", description: "Three to a row from 480px; two below" },
    4: { classes: "grid-cols-2 @kv:grid-cols-4", description: "Four to a row from 480px, for short values (counts, sizes); two below" },
  },
} as const;
export const KAESO_KEY_VALUE_DEFAULT_VARIANTS = { layout: "columns", columns: 2 } as const;

export interface KeyValueItem {
  label: ReactNode;
  value: ReactNode;
  copy?: string | undefined;
  mono?: boolean | undefined;
  wrap?: boolean | undefined;
  span?: "row" | undefined;
  action?: ReactNode | undefined;
}

export interface KeyValueProps {
  items: KeyValueItem[];
  layout?: keyof typeof KAESO_KEY_VALUE_VARIANTS.layout | undefined;
  columns?: keyof typeof KAESO_KEY_VALUE_VARIANTS.columns | undefined;
  className?: string | undefined;
}

const isEmpty = (value: ReactNode) => value === undefined || value === null || value === "";

export const KeyValue = forwardRef<HTMLDListElement, KeyValueProps>(function KeyValue({ items, layout = "columns", columns = 2, className }, ref) {
  const grid = layout === "grid";
  const beside = layout === "columns";
  const list = (
    <dl
      ref={ref}
      className={cn("-my-6", KAESO_KEY_VALUE_VARIANTS.layout[layout].classes, grid && KAESO_KEY_VALUE_VARIANTS.columns[columns].classes, className)}
    >
      {items.map((it, i) => (
        <div key={i} className={cn(beside ? "contents" : "flex min-w-0 flex-col gap-2 py-6", grid && it.span === "row" && "col-span-full")}>
          {/* Labels and mono values take the body text's 20px line, so a pair's baselines meet. */}
          <dt className={cn("min-w-0 text-small font-medium text-fg-secondary", beside && "py-6 leading-body wrap-anywhere", grid && "flex")}>
            {grid ? <TruncatedText>{it.label}</TruncatedText> : it.label}
          </dt>
          <dd
            className={cn(
              "group/kv flex min-w-0 items-start gap-4 text-body text-fg",
              beside && "py-6",
              it.mono && !isEmpty(it.value) && "mono text-small leading-body",
            )}
          >
            {isEmpty(it.value) ? (
              <span className="text-fg-tertiary">—</span>
            ) : it.wrap === false ? (
              <TruncatedText className="block min-w-0">{it.value}</TruncatedText>
            ) : (
              <span className="min-w-0 wrap-anywhere whitespace-pre-line">{it.value}</span>
            )}
            {it.copy && (
              <span className="-my-2 flex shrink-0 opacity-0 transition-control group-hover/kv:opacity-100 coarse:opacity-100 focus-within:opacity-100">
                <CopyButton value={it.copy} size="xs" />
              </span>
            )}
            {it.action && (
              <span data-line-end="" className="-my-2 ms-auto flex shrink-0">
                {it.action}
              </span>
            )}
          </dd>
        </div>
      ))}
    </dl>
  );
  return grid ? <div className="@container min-w-0">{list}</div> : list;
});
KeyValue.displayName = "KeyValue";
