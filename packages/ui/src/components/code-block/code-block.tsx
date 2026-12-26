import { Fragment, forwardRef, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Tabs as BaseTabs } from "@base-ui/react/tabs";
import { cn } from "../../utils/cn.js";
import { CopyButton } from "../copy-button/copy-button.js";
import { SwapText } from "../swap-text/swap-text.js";
import { highlight, highlightNow, type CodeLang, type CodeToken } from "./highlighter.js";
import { INDENT, dropIndent } from "./indent.js";
import { numberWidth } from "./numbers.js";
import { softBreaks, splitWords, type WordPart } from "./words.js";
import { Text } from "../text/text.js";
import { Icon } from "../icon/icon.js";
import { icons } from "../../icons/vocabulary.js";
import { useUiText } from "../../i18n/context.js";
import { useScrollFadeX } from "../../hooks/use-scroll-fade.js";
import { useOnPlate } from "../../utils/inset.js";
import { useHydrating } from "../../hooks/use-hydrating.js";

export const KAESO_CODE_BLOCK_VARIANTS = {
  surface: {
    well: { classes: "rounded-well bg-fill-1", description: "A flat plate: cut corners (radius 6), fill, no ring (default)" },
    plain: { classes: "bg-transparent", description: "No surface, inside another plate" },
  },
} as const;
export const KAESO_CODE_BLOCK_DEFAULT_VARIANTS = { surface: "well" } as const;

function diffLineClass(line: string): string | false {
  if (line.startsWith("+") && !line.startsWith("+++")) return "bg-diff-added";
  if (line.startsWith("-") && !line.startsWith("---")) return "bg-diff-removed";
  return false;
}

// Each word is one inline box, so a wrapped line breaks only at its spaces: never after a flag's hyphen or inside an identifier, which browsers allow in text. A word wider than the line breaks after a separator (/ . _ : = , -) or between camel-case parts, and only past those anywhere.
function Words({ tokens }: { tokens: readonly WordPart[] }) {
  const words = splitWords(tokens);
  if (!words.length) return " ";
  return words.map((word, i) =>
    typeof word === "string" ? (
      word
    ) : (
      <span key={i} className="inline-block max-w-full indent-0 align-top wrap-anywhere">
        {word.map((part, j) => (
          <span key={j} className={part.className || undefined}>
            {softBreaks(part.content).map((piece, k) => (
              <Fragment key={k}>
                {k > 0 && <wbr />}
                {piece}
              </Fragment>
            ))}
          </span>
        ))}
      </span>
    ),
  );
}

export interface CodeTab {
  label: string;
  code: string;
  lang?: CodeLang | undefined;
  title?: ReactNode | undefined;
}

export interface CodeBlockProps {
  code?: string | undefined;
  lang?: CodeLang | undefined;
  tabs?: CodeTab[] | undefined;
  tab?: string | undefined;
  onTabChange?: ((label: string) => void) | undefined;
  title?: ReactNode | undefined;
  lineNumbers?: boolean | undefined;
  highlightLines?: number[] | undefined;
  collapseAfter?: number | undefined;
  surface?: keyof typeof KAESO_CODE_BLOCK_VARIANTS.surface | undefined;
  copy?: boolean | undefined;
  onCopy?: ((code: string) => void) | undefined;
  wrap?: boolean | "phone" | undefined;
  className?: string | undefined;
}

export const CodeBlock = forwardRef<HTMLDivElement, CodeBlockProps>(function CodeBlock(
  {
    code = "",
    lang = "ts",
    tabs,
    tab: chosen,
    onTabChange,
    title,
    lineNumbers,
    highlightLines = [],
    collapseAfter = 24,
    surface: chosenSurface,
    copy = true,
    onCopy,
    wrap = false,
    className,
  },
  ref,
) {
  const [own, setOwn] = useState(0);
  const plate = useOnPlate();
  const surface = chosenSurface ?? (plate ? "plain" : "well");
  const match = chosen === undefined ? -1 : (tabs?.findIndex((item) => item.label === chosen) ?? -1);
  const tab = match >= 0 ? match : own;
  const choose = (i: number) => {
    setOwn(i);
    const label = tabs?.[i]?.label;
    if (label !== undefined) onTabChange?.(label);
  };
  const t = useUiText();
  const current = tabs?.[tab] ?? { label: "", code, lang };
  const text = current.code.replace(/\r\n?/g, "\n").replace(/\n$/, "");
  const lines = useMemo(() => text.split("\n"), [text]);
  const [highlighted, setHighlighted] = useState<{ text: string; lang: CodeLang; tokens: CodeToken[][] | null } | null>(null);
  const [expanded, setExpanded] = useState(false);
  const grammar = current.lang ?? "ts";
  const hydrating = useHydrating();
  const instant = useMemo(() => (hydrating ? undefined : highlightNow(text, grammar)), [hydrating, text, grammar]);
  useEffect(() => {
    if (instant !== undefined) return;
    let alive = true;
    highlight(text, grammar)
      .then((tokens) => alive && setHighlighted({ text, lang: grammar, tokens }))
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [text, grammar, instant]);
  const tokenLines = instant !== undefined ? instant : highlighted && highlighted.lang === grammar && highlighted.text === text ? highlighted.tokens : null;
  const collapsed = collapseAfter > 0 && lines.length > collapseAfter && !expanded;
  const visible = collapsed ? collapseAfter : lines.length;
  const scroller = useRef<HTMLDivElement | null>(null);
  const tabList = useRef<HTMLDivElement | null>(null);
  // Tabs past the header's width scroll sideways; the chosen one is brought into view without moving the page.
  useEffect(() => {
    const list = tabList.current;
    const el = list?.children[tab] as HTMLElement | undefined;
    if (!list || !el) return;
    // Measured from the bar itself: offsetLeft counts from the block's own box, past the header's padding and its title.
    const start = el.getBoundingClientRect().left - list.getBoundingClientRect().left + list.scrollLeft;
    const end = start + el.offsetWidth;
    if (start < list.scrollLeft) list.scrollLeft = start;
    else if (end > list.scrollLeft + list.clientWidth) list.scrollLeft = end - list.clientWidth;
  }, [tab]);
  const tabTitle = tabs?.[tab]?.title;
  useScrollFadeX(scroller, "code", !!tabs);
  const header = !!(title || tabs);
  const edge = plate && !chosenSurface && !header;
  const digits = numberWidth(lines.length);
  const codeClass = cn(
    "relative overflow-x-auto overscroll-x-contain scrollbar-quiet scroll-fade-x focus-ring-inset",
    edge ? "py-4" : "py-16",
    collapsed && "overflow-y-hidden",
    copy && !header && "coarse:mr-40",
  );
  const source = (
    <pre
      className={cn("mono text-small text-fg", collapsed && "scroll-fade-y")}
      style={collapsed ? { ["--scroll-area-overflow-y-end" as string]: "40px" } : undefined}
    >
      <code className={cn("grid", !wrap && "min-w-max", wrap === "phone" && "sm:min-w-max")}>
        {lines.slice(0, visible).map((line, i) => {
          const lit = highlightLines.includes(i + 1);
          return (
            <span
              key={i}
              className={cn(
                "flex leading-code",
                !edge && "px-16",
                wrap === true && "whitespace-pre-wrap wrap-anywhere",
                wrap === "phone" && "max-sm:whitespace-pre-wrap max-sm:wrap-anywhere",
                current.lang === "diff" && diffLineClass(line),
                lit && "bg-fill-2",
                i === 0 && copy && !header && "pr-48 coarse:pr-16",
              )}
            >
              {lineNumbers && (
                <span className={cn("mr-16 inline-block shrink-0 text-right select-none tabular", digits, lit ? "text-fg-secondary" : "text-fg-tertiary")}>
                  {i + 1}
                </span>
              )}
              {wrap && INDENT.test(line) && <span className="shrink-0 whitespace-pre">{INDENT.exec(line)?.[0]}</span>}
              {/* Not sized to its words: their width counts the negative indent, leaving the box 16px narrower than its words,
                  so a lone word (max-w-full) wrapped inside itself. */}
              <span className={cn("min-w-0", wrap === true && "flex-1 pl-16 -indent-16", wrap === "phone" && "max-sm:flex-1 max-sm:pl-16 max-sm:-indent-16")}>
                {wrap ? (
                  <Words
                    tokens={
                      tokenLines?.[i]?.length
                        ? dropIndent(tokenLines[i], INDENT.exec(line)?.[0].length ?? 0)
                        : [{ content: line.replace(INDENT, ""), className: "" }]
                    }
                  />
                ) : tokenLines?.[i]?.length ? (
                  tokenLines[i].map((token, j) => (
                    <span key={j} className={token.className || undefined}>
                      {token.content}
                    </span>
                  ))
                ) : (
                  line || " "
                )}
              </span>
            </span>
          );
        })}
      </code>
    </pre>
  );

  return (
    <div ref={ref} className={cn("group/code relative min-w-0", KAESO_CODE_BLOCK_VARIANTS.surface[surface].classes, className)}>
      <BaseTabs.Root value={tab} onValueChange={(v: unknown) => choose(Number(v))}>
        {header && (
          <div className="flex h-44 items-center gap-4 px-6 hairline-b-strong">
            {title && (
              <Text as="span" variant="small" tone="secondary" mono truncate className="px-10">
                {title}
              </Text>
            )}
            {tabs && (
              <BaseTabs.List
                ref={tabList}
                aria-label={t("codeBlock.language", "Language")}
                className="flex min-w-0 shrink items-center gap-2 self-stretch overflow-x-auto overscroll-x-contain px-2 scrollbar-quiet"
              >
                {tabs.map((item, i) => (
                  <BaseTabs.Tab
                    key={item.label}
                    value={i}
                    className={cn(
                      "relative inline-flex h-28 shrink-0 cursor-pointer items-center rounded-pill px-10 text-small font-medium whitespace-nowrap transition-control tap-target focus-ring",
                      i === tab ? "segment-indicator-raised text-fg shadow-segment" : "text-fg-secondary hover:text-fg active:bg-fill-2",
                    )}
                  >
                    {item.label}
                  </BaseTabs.Tab>
                ))}
              </BaseTabs.List>
            )}
            {tabTitle && (
              <Text as="span" variant="small" tone="secondary" mono truncate className="min-w-0 px-10">
                {tabTitle}
              </Text>
            )}
            {copy && (
              <span className="ml-auto shrink-0">
                <CopyButton value={text} label={t("codeBlock.copy", "Copy code")} {...(onCopy ? { onCopy } : {})} />
              </span>
            )}
          </div>
        )}
        {tabs ? (
          <BaseTabs.Panel ref={scroller} value={tab} className={codeClass}>
            {source}
          </BaseTabs.Panel>
        ) : (
          <div
            ref={scroller}
            tabIndex={0}
            role="group"
            aria-label={typeof title === "string" ? t("codeBlock.titledCode", "{title} code", { title }) : t("codeBlock.code", "Code")}
            className={codeClass}
          >
            {source}
          </div>
        )}
      </BaseTabs.Root>
      {collapseAfter > 0 && lines.length > collapseAfter && (
        <div className="flex px-6 pb-6">
          <button
            type="button"
            aria-expanded={expanded}
            onClick={() => setExpanded((e) => !e)}
            className="relative inline-flex h-28 cursor-pointer items-center gap-4 rounded-pill ps-10 pe-8 text-small font-medium text-fg-secondary transition-control tap-target hover:text-fg active:bg-fill-2 focus-ring"
          >
            <SwapText reserve={[t("codeBlock.showLess", "Show less"), t("codeBlock.showAllLines", "Show all {count} lines", { count: String(lines.length) })]}>
              {expanded ? t("codeBlock.showLess", "Show less") : t("codeBlock.showAllLines", "Show all {count} lines", { count: String(lines.length) })}
            </SwapText>
            <span aria-hidden className={cn("inline-flex transition-control reduced:transition-none", expanded && "rotate-180")}>
              <Icon icon={icons.chevronDown} size="xs" />
            </span>
          </button>
        </div>
      )}
      {copy && !header && (
        <div
          className={cn(
            "absolute opacity-0 transition-control group-hover/code:opacity-100 coarse:opacity-100 focus-within:opacity-100",
            edge ? "top-0 right-0" : "top-10 right-10",
          )}
        >
          <CopyButton value={text} label={t("codeBlock.copy", "Copy code")} {...(onCopy ? { onCopy } : {})} />
        </div>
      )}
    </div>
  );
});
CodeBlock.displayName = "CodeBlock";
