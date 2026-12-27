import type * as React from "react";
import { createContext, forwardRef, Fragment, useContext, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon } from "../icon/icon.js";
import { Button } from "../button/button.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { useOnPlate } from "../../utils/inset.js";
import { useCopy } from "../../hooks/use-copy.js";
import { copyText } from "../../utils/copy-text.js";
import { useFormatters } from "../../i18n/formatters.js";
import { useUiText } from "../../i18n/context.js";

export const KAESO_JSON_VIEW_VARIANTS = {
  surface: {
    well: { classes: "rounded-group bg-fill-1 px-8 py-16", description: "On a flat plate: a fill, no ring (default)" },
    plain: { classes: "-mx-8", description: "No surface" },
  },
} as const;
export const KAESO_JSON_VIEW_DEFAULT_VARIANTS = { surface: "well" } as const;

type Json = string | number | boolean | null | undefined | Json[] | { [k: string]: Json };
type Key = string | number;

export interface JsonViewProps {
  value: unknown;
  defaultDepth?: number | undefined;
  query?: string | undefined;
  /** @deprecated The next minor release removes it; leave it out, the plate it stands in decides. */
  surface?: keyof typeof KAESO_JSON_VIEW_VARIANTS.surface | undefined;
  className?: string | undefined;
}

const INDENT = 16;

// A text past either starts folded, or a system prompt pushes the rest of the request out of sight.
const LONG_LINES = 24;
const LONG_CHARS = 2000;

const childrenOf = (v: Json): [Key, Json][] => (Array.isArray(v) ? v.map((x, i) => [i, x]) : v !== null && typeof v === "object" ? Object.entries(v) : []);

const PLAIN_KEY = /^[\p{ID_Start}$_][\p{ID_Continue}$]*$/u;
function pathOf(parent: string, key: Key): string {
  if (typeof key === "number") return `${parent}[${key}]`;
  if (!PLAIN_KEY.test(key)) return `${parent}[${JSON.stringify(key)}]`;
  return parent ? `${parent}.${key}` : key;
}

const cut = (text: string, chars: number) => (text.length > chars ? `${text.slice(0, chars).replace(/[\ud800-\udbff]$/, "")}…` : text);
const isLong = (text: string) => text.length > LONG_CHARS || text.split("\n", LONG_LINES + 1).length > LONG_LINES;
const beginning = (text: string) => cut(text.split("\n", 4).join("\n"), 280).replace(/…?$/, "…");

/** What a folded object or array begins with, so that one tells the user's message from the system's without opening either. */
function glimpse(v: Json): string {
  if (typeof v === "string") return JSON.stringify(cut(v, 60));
  if (v === null || typeof v !== "object") return String(v);
  const empty = !childrenOf(v).length;
  return Array.isArray(v) ? (empty ? "[]" : "[…]") : empty ? "{}" : "{…}";
}

/** The paths of everything that has the text in it, or in something under it. */
function pathsWith(value: Json, query: string): Set<string> {
  const found = new Set<string>();
  const has = (text: string) => text.toLowerCase().includes(query);
  const look = (v: Json, path: string): boolean => {
    const children = childrenOf(v);
    let hit = !children.length && has(String(v));
    for (const [k, child] of children) hit = look(child, pathOf(path, k)) || (typeof k === "string" && has(k)) || hit;
    if (hit) found.add(path);
    return hit;
  };
  look(value, "");
  return found;
}

interface Tree {
  defaultDepth: number;
  query: string;
  found: Set<string>;
  announce: (text: string) => void;
}
const TreeContext = createContext<Tree>({ defaultDepth: 2, query: "", found: new Set(), announce: () => undefined });

/** Text as JSON writes it, line breaks and tabs both written and made. What a person marks and copies is the text itself, without the escapes. */
function Escaped({ text }: { text: string }) {
  const escape = (c: string) => <span className="text-code-punctuation select-none">{c}</span>;
  return text.split(/([\\"\p{Cc}])/u).map((part, i) => (
    <Fragment key={i}>
      {i % 2 === 0 ? (
        part
      ) : part === "\n" ? (
        <>
          {escape("\\n")}
          <br />
        </>
      ) : part === '"' || part === "\\" || part === "\t" ? (
        <>
          {escape(part === "\t" ? "\\t" : "\\")}
          {part}
        </>
      ) : (
        escape(JSON.stringify(part).slice(1, -1))
      )}
    </Fragment>
  ));
}

function Marked({ text }: { text: string }) {
  const { query } = useContext(TreeContext);
  if (!query) return <Escaped text={text} />;
  const parts: ReactNode[] = [];
  const lower = text.toLowerCase();
  let from = 0;
  for (let at = lower.indexOf(query); at >= 0; at = lower.indexOf(query, from)) {
    parts.push(
      <Escaped key={from} text={text.slice(from, at)} />,
      <mark key={`${at}m`} className="rounded-cell bg-warning-tint text-inherit ring-mark">
        <Escaped text={text.slice(at, at + query.length)} />
      </mark>,
    );
    from = at + query.length;
  }
  return [...parts, <Escaped key={from} text={text.slice(from)} />];
}

function RowActions({ value, path }: { value: Json; path: string }) {
  const t = useUiText();
  const label = path ? t("jsonView.copyValue", "Copy value") : t("jsonView.copy", "Copy JSON");
  return (
    <span
      aria-hidden
      className={cn(
        "absolute top-2 right-8 flex rounded-cell opacity-0 coarse:py-6 group-hover/row:opacity-100 group-focus-within/row:opacity-100",
        path ? "bg-fill-2 coarse:gap-20" : "group-hover/code:opacity-100 coarse:opacity-100",
      )}
      // The row keeps the focus, and with it its place for the arrow keys.
      onMouseDown={(e) => e.preventDefault()}
      onClick={(e) => e.stopPropagation()}
    >
      <RowAction icon={icons.copy} label={label} done={t("copyButton.copied", "Copied")} text={() => textOf(value)} />
      {path && (
        <RowAction
          icon={icons.code}
          label={t("jsonView.copyPath", "Copy path {path}", { path })}
          done={t("jsonView.pathCopied", "Path copied")}
          text={() => path}
        />
      )}
    </span>
  );
}

const textOf = (value: Json) => (typeof value === "string" ? value : (JSON.stringify(value, null, 2) ?? ""));

function RowAction({ icon, label, done, text }: { icon: typeof icons.copy; label: string; done: string; text: () => string }) {
  const { copied, copy } = useCopy();
  const { announce } = useContext(TreeContext);
  const [hover, setHover] = useState(false);
  return (
    <Tooltip content={copied ? done : label} open={copied || hover} onOpenChange={setHover}>
      <Button
        tooltip={false}
        tabIndex={-1}
        size="xs"
        variant="ghost"
        icon={copied ? icons.check : icon}
        aria-label={label}
        className="-my-4"
        onClick={() => void copy(text()).then((ok) => ok && announce(done))}
      />
    </Tooltip>
  );
}

function Count({ value }: { value: Json }) {
  const t = useUiText();
  const { formatNumber } = useFormatters();
  const count = typeof value === "string" ? value.length : childrenOf(value).length;
  const n = formatNumber(count);
  if (typeof value === "string") return t("jsonView.characters", "{count, plural, one {{n} character} other {{n} characters}}", { count, n });
  return Array.isArray(value)
    ? t("jsonView.items", "{count, plural, one {{n} item} other {{n} items}}", { count, n })
    : t("jsonView.keys", "{count, plural, one {{n} key} other {{n} keys}}", { count, n });
}

function Node({ name, value, path, depth, last }: { name?: Key | undefined; value: Json; path: string; depth: number; last: boolean }) {
  const t = useUiText();
  const { defaultDepth, query, found, announce } = useContext(TreeContext);
  const children = childrenOf(value);
  const long = typeof value === "string" && isLong(value);
  const folds = long || children.length > 0;
  const [chosen, setChosen] = useState(!long && depth < defaultDepth);
  // While one searches, what has the text in it is open; one's own folding of it holds for this search only.
  const [searched, setSearched] = useState({ query: "", open: true });
  const searching = !!query && found.has(path);
  const open = folds && (searching ? searched.query !== query || searched.open : chosen);
  // The buttons of a row come with the first pointer or focus on it: a body has thousands of rows.
  const [met, setMet] = useState(!depth);
  const toggle = () => (searching ? setSearched({ query, open: !open }) : setChosen(!open));

  const onKeyDown = (e: React.KeyboardEvent) => {
    if (e.target !== e.currentTarget || !(e.metaKey || e.ctrlKey) || !(e.key.toLowerCase() === "c" || (e.altKey && e.code === "KeyC"))) return;
    if (getSelection()?.isCollapsed === false) return;
    const ofPath = e.altKey && !!path;
    e.preventDefault();
    void copyText(ofPath ? path : textOf(value)).then(
      (ok) => ok && announce(ofPath ? t("jsonView.pathCopied", "Path copied") : t("copyButton.copied", "Copied")),
    );
  };

  const [opening, closing] = Array.isArray(value) ? ["[", "]"] : ["{", "}"];
  const comma = !last && ",";
  return (
    <>
      <div
        role="treeitem"
        aria-level={depth + 1}
        aria-expanded={folds ? open : undefined}
        tabIndex={depth ? -1 : 0}
        className={cn("group/row relative flex min-h-20 items-start rounded-cell px-8 hover:bg-fill-2 coarse:py-6 focus-ring-inset", folds && "cursor-pointer")}
        onPointerEnter={() => setMet(true)}
        onFocus={() => setMet(true)}
        onKeyDown={onKeyDown}
        // Not after dragging over the row's words to mark them.
        onClick={folds ? (e) => (!e.detail || getSelection()?.isCollapsed !== false) && toggle() : undefined}
      >
        {depth > 0 && (
          <span aria-hidden className="flex h-20 w-16 shrink-0 items-center" style={{ marginLeft: (depth - 1) * INDENT }}>
            {folds && <Icon icon={icons.chevronRight} size="xs" className={cn("transition-control", open && "rotate-90")} />}
          </span>
        )}
        <span
          className={cn("min-w-120 flex-1", children.length && !open ? "truncate" : "pr-48 pl-16 -indent-16 whitespace-pre-wrap wrap-anywhere coarse:pr-16")}
        >
          {typeof name === "number" ? (
            <span className="tabular select-none">{name}: </span>
          ) : (
            name !== undefined && (
              <>
                "<Marked text={name} />
                ":{" "}
              </>
            )
          )}
          {children.length ? (
            open ? (
              opening
            ) : (
              <>
                {opening}{" "}
                {children
                  .slice(0, 6)
                  .map(([k, v]) => (typeof k === "number" ? glimpse(v) : `${JSON.stringify(k)}: ${glimpse(v)}`))
                  .join(", ")}
                {children.length > 6 && ", …"} {closing}
                {comma}
              </>
            )
          ) : (
            <>
              {typeof value === "string" ? (
                <bdi className="text-fg">
                  "<Marked text={long && !open ? beginning(value) : value} />"
                </bdi>
              ) : value !== null && typeof value === "object" ? (
                opening + closing
              ) : (
                <span className="text-code-constant tabular">
                  <Marked text={String(value)} />
                </span>
              )}
              {comma}
              {long && !open && (
                <span className="select-none">
                  {" "}
                  <Count value={value} />
                </span>
              )}
            </>
          )}
        </span>
        {children.length > 0 && !open && (
          <span className="shrink-0 pl-16 select-none group-hover/row:opacity-0">
            <Count value={value} />
          </span>
        )}
        {met && <RowActions value={value} path={path} />}
      </div>
      {open && children.length > 0 && (
        <>
          {children.map(([k, v], i) => (
            <Node key={k} name={k} value={v} path={pathOf(path, k)} depth={depth + 1} last={i === children.length - 1} />
          ))}
          <div aria-hidden className="min-h-20 coarse:py-6" style={{ paddingLeft: depth * INDENT + 8 }}>
            {closing}
            {comma}
          </div>
        </>
      )}
    </>
  );
}

const rowsOf = (tree: HTMLElement) => [...tree.querySelectorAll<HTMLElement>("[role=treeitem]")];
const levelOf = (row: HTMLElement | undefined) => Number(row?.getAttribute("aria-level") ?? 0);

function walk(e: React.KeyboardEvent<HTMLElement>) {
  const row = e.target as HTMLElement;
  if (row.getAttribute("role") !== "treeitem" || e.metaKey || e.ctrlKey || e.altKey) return;
  const rows = rowsOf(e.currentTarget);
  const at = rows.indexOf(row);
  const open = row.getAttribute("aria-expanded");
  const next = rows[at + 1];
  if (e.key === "ArrowDown") next?.focus();
  else if (e.key === "ArrowUp") rows[at - 1]?.focus();
  else if (e.key === "Home") rows[0]?.focus();
  else if (e.key === "End") rows.at(-1)?.focus();
  else if (e.key === "ArrowRight") {
    if (open === "false") row.click();
    else if (levelOf(next) > levelOf(row)) next?.focus();
  } else if (e.key === "ArrowLeft") {
    if (open === "true") row.click();
    else rows.findLast((r, i) => i < at && levelOf(r) < levelOf(row))?.focus();
  } else if ((e.key === "Enter" || e.key === " ") && open) row.click();
  else return;
  e.preventDefault();
}

export const JsonView = forwardRef<HTMLDivElement, JsonViewProps>(function JsonView(
  { value, defaultDepth = 2, query: typed = "", surface: chosenSurface, className },
  ref,
) {
  const t = useUiText();
  const plate = useOnPlate();
  const surface = chosenSurface ?? (plate ? "plain" : "well");
  const [said, setSaid] = useState("");
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const root = useRef<HTMLDivElement>(null);
  const query = typed.toLowerCase();
  const tree = useMemo<Tree>(
    () => ({
      defaultDepth,
      query,
      found: query ? pathsWith(value as Json, query) : new Set(),
      announce: (text) => {
        setSaid("");
        clearTimeout(timer.current);
        timer.current = setTimeout(() => setSaid(text), 50);
      },
    }),
    [value, query, defaultDepth],
  );
  // The tree is one tab stop, on the row last focused. It moves in the page itself: a state of the tree would draw every row again.
  useLayoutEffect(() => {
    const rows = root.current ? rowsOf(root.current) : [];
    if (rows[0] && !rows.some((r) => r.tabIndex === 0)) rows[0].tabIndex = 0;
  });
  return (
    <div
      ref={ref}
      dir="ltr"
      className={cn(
        "group/code mono overflow-x-auto overscroll-x-contain text-small leading-code text-code-punctuation scrollbar-quiet",
        KAESO_JSON_VIEW_VARIANTS.surface[surface].classes,
        className,
      )}
    >
      <TreeContext.Provider value={tree}>
        <div
          ref={root}
          role="tree"
          aria-label={t("jsonView.label", "JSON")}
          onKeyDown={walk}
          onFocus={(e) => {
            if (e.target.getAttribute("role") !== "treeitem") return;
            for (const r of e.currentTarget.querySelectorAll<HTMLElement>('[tabindex="0"]')) r.tabIndex = -1;
            e.target.tabIndex = 0;
          }}
        >
          <Node value={value as Json} path="" depth={0} last />
        </div>
      </TreeContext.Provider>
      <div role="status" className="sr-only">
        {said}
      </div>
    </div>
  );
});
JsonView.displayName = "JsonView";
