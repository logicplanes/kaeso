import { Fragment, Suspense, lazy, useId, useRef, type ComponentType, type ReactNode } from "react";
import { flushSync } from "react-dom";
import {
  Banner,
  Checkbox,
  Code,
  CodeBlock,
  Figure,
  Link,
  MODEL_SERVER_SITES,
  ScrollArea,
  Separator,
  Table,
  Text,
  ThemeImage,
  VisuallyHidden,
} from "@logicplanes/kaeso-ui";
import type { Locale } from "~/i18n/locales";
import { useSiteLocale, useText, type Translate } from "~/i18n/text";
import type { MessageKey } from "~/i18n/messages";
import type { Block, CalloutKind, CodeTab, Inline, LinkCard, ListItem, Picture } from "./ast";
import { chooseCodeTab, useCodeTab } from "./code-tab";
import { plainText } from "./plain";

type Size = "body-lg" | "body" | "small";
interface Ctx {
  size: Size;
  tone: "default" | "secondary";
  t: Translate;
  locale: Locale;
  cell?: boolean;
  whole?: boolean;
  linkless?: boolean;
  tableLabel?: string;
}

const CALLOUT: Record<CalloutKind, { key: MessageKey; tone: "neutral" | "info" | "success" | "warning" }> = {
  note: { key: "callout.note", tone: "neutral" },
  tip: { key: "callout.tip", tone: "success" },
  important: { key: "callout.important", tone: "info" },
  warning: { key: "callout.warning", tone: "warning" },
  caution: { key: "callout.caution", tone: "warning" },
};

const LIST_SEPARATOR: Record<Locale, string> = { en: ", ", de: ", ", "zh-CN": "、" };
const SHORT_COLUMN = 20;
const MANY_COLUMNS = 5;
const NARROW_CELLS = 4;
const LONG_HEADER = 24;
const WHOLE_NAME = 30;
const WIDE = /[\u2e80-\u9fff\uac00-\ud7af\uf900-\ufaff\ufe30-\ufe4f\uff00-\uffef]/u;

function width(s: string): number {
  let n = 0;
  for (const ch of s) n += WIDE.test(ch) ? 2 : 1;
  return n;
}

function shortColumns(rows: Inline[][][], columns: number): boolean[] {
  return Array.from({ length: columns }, (_, j) => rows.every((row) => width(plainText(row[j] ?? [])) <= SHORT_COLUMN));
}

const SOFT_BREAK = /(?<=\S[./_:,({[@=-]+)(?=[^\s./_:,(){}[\]@=-])|(?<=[a-z\d])(?=[A-Z][a-z])/;
const CJK_LIST_PUNCTUATION = /[、，；：]$/;

function codeText(v: string): ReactNode[] {
  return v.split(SOFT_BREAK).map((part, i) => (
    <Fragment key={i}>
      {i > 0 && <wbr />}
      {part}
    </Fragment>
  ));
}

function inline(xs: Inline[], ctx: Ctx): ReactNode[] {
  return xs.map((x, i) => {
    switch (x.t) {
      case "text":
        return (
          <Fragment key={i}>
            {x.v}
            {xs[i + 1]?.t === "code" && CJK_LIST_PUNCTUATION.test(x.v) && <wbr />}
          </Fragment>
        );
      case "strong":
        return (
          <Text key={i} as="strong" variant={ctx.size} weight="semibold" tone="inherit">
            {inline(x.c, ctx)}
          </Text>
        );
      case "em":
        return <em key={i}>{inline(x.c, ctx)}</em>;
      case "del":
        return <del key={i}>{inline(x.c, ctx)}</del>;
      case "code":
        return (
          <Code key={i} flow={ctx.cell ? "cell" : "text"} {...(ctx.whole && x.v.length <= WHOLE_NAME ? { whole: true } : {})}>
            {x.v}
          </Code>
        );
      case "br":
        return <br key={i} />;
      case "link": {
        if (ctx.linkless) return <Fragment key={i}>{inline(x.c, ctx)}</Fragment>;
        const leaves = x.kind === "external" || x.kind === "file";
        const bare = x.kind === "external" && plainText(x.c).replace(/\/$/, "") === x.href.replace(/^mailto:/, "").replace(/\/$/, "");
        return (
          <Link
            key={i}
            href={x.href}
            external={leaves && !bare}
            {...(x.title ? { title: x.title } : {})}
            className={`${leaves && !bare ? "max-w-full" : "inline"}${ctx.cell ? "" : " wrap-anywhere"}`}
          >
            {inline(x.c, ctx)}
          </Link>
        );
      }
      case "img":
        return (
          <img
            key={i}
            src={x.src}
            alt={x.alt}
            {...(x.title ? { title: x.title } : {})}
            {...(x.width && x.height ? { width: x.width, height: x.height } : {})}
            loading="lazy"
            decoding="async"
            className="inline-block max-w-full align-top"
          />
        );
    }
  });
}

const DIAGRAM_MIN_WIDTHS = [
  [320, "min-w-320"],
  [360, "min-w-360"],
  [440, "min-w-440"],
  [480, "min-w-480"],
  [560, "min-w-560"],
] as const;
const DIAGRAM_SHRINK = 0.75;

export function diagramMinWidth(width: number): string | undefined {
  const least = width * DIAGRAM_SHRINK;
  if (least < DIAGRAM_MIN_WIDTHS[0][0]) return undefined;
  return DIAGRAM_MIN_WIDTHS.find(([min]) => min >= least)?.[1] ?? "min-w-560";
}

const PROVIDER_PAGE = /^https:\/\/kpmr\.kaeso\.app\/(?:[a-z]{2}(?:-[A-Z]{2})?\/)?providers\/([a-z0-9-]+)$/;
// Links to a bare host carry a trailing slash by the time they get here.
const withoutSlash = (href: string) => href.replace(/\/$/, "");
const SERVER_AT = new Map(Object.entries(MODEL_SERVER_SITES).map(([id, site]) => [withoutSlash(site), id]));

// Few pages list providers, and the makers' names and marks behind a tile are as much as all other text parts together.
// Without a network the row keeps the tile's room empty: a picture that is missing is no reason to lose the page.
const TileRoom = () => <span className="w-20 shrink-0" />;
const ProviderTile = lazy<ComponentType<{ provider: string }>>(() => import("./provider-tile").catch(() => ({ default: TileRoom })));

// A row that opens with the link to a provider or a model server shows its tile before the name, as the console does. A long
// name wraps beside the tile, never under it.
function withTile([first]: Inline[], name: ReactNode): ReactNode {
  const id = first?.t === "link" ? (PROVIDER_PAGE.exec(first.href)?.[1] ?? SERVER_AT.get(withoutSlash(first.href))) : undefined;
  if (!id) return name;
  return (
    <span className="flex items-start gap-8">
      <Suspense fallback={<TileRoom />}>
        <ProviderTile provider={id} />
      </Suspense>
      <span className="min-w-0">{name}</span>
    </span>
  );
}

const hasLink = (xs: Inline[]): boolean => xs.some((x) => x.t === "link" || ("c" in x && hasLink(x.c)));

function scrollParent(el: HTMLElement): Element | null {
  for (let parent = el.parentElement; parent; parent = parent.parentElement) {
    const { overflowY } = getComputedStyle(parent);
    if ((overflowY === "auto" || overflowY === "scroll") && parent.scrollHeight > parent.clientHeight) return parent;
  }
  return document.scrollingElement ?? document.documentElement;
}

// A fence marked `collapsed` shows this many lines until the reader asks for all of them.
const COLLAPSED = 8;

function CodeGroup({ tabs, collapsed }: { tabs: CodeTab[]; collapsed?: boolean | undefined }) {
  const chosen = useCodeTab();
  const ref = useRef<HTMLDivElement>(null);
  const choose = (label: string) => {
    const el = ref.current;
    const before = el?.getBoundingClientRect().top ?? 0;
    flushSync(() => chooseCodeTab(label));
    if (!el) return;
    const moved = el.getBoundingClientRect().top - before;
    if (moved !== 0) scrollParent(el)?.scrollBy(0, moved);
  };
  return <CodeBlock ref={ref} tabs={tabs} tab={chosen} onTabChange={choose} collapseAfter={collapsed ? COLLAPSED : 0} wrap="phone" />;
}

function LinkCards({ items, ctx }: { items: LinkCard[]; ctx: Ctx }) {
  const text: Ctx = { ...ctx, size: "body", linkless: true };
  return (
    <ul className="grid gap-12 sm:grid-cols-2">
      {items.map((card, i) => (
        <li key={i} className="flex min-w-0">
          <Link href={card.href} variant="card" className="w-full min-w-0">
            <Text as="span" variant="body" weight="medium" tone="inherit" className="wrap-break-word">
              {inline(card.title, text)}
            </Text>
            {card.description.length > 0 && (
              <Text as="span" variant="small" tone="secondary" className="text-pretty wrap-break-word">
                {inline(card.description, text)}
              </Text>
            )}
          </Link>
        </li>
      ))}
    </ul>
  );
}

// A screenshot is drawn at two device pixels a point, so it shows at half its file's size.
const SCREENSHOT_SCALE = 2;

function ImageFigure({ image, ctx }: { image: Picture; ctx: Ctx }) {
  const raster = !image.src.endsWith(".svg");
  const size =
    image.width && image.height
      ? raster
        ? { width: Math.round(image.width / SCREENSHOT_SCALE), height: Math.round(image.height / SCREENSHOT_SCALE) }
        : { width: image.width, height: image.height }
      : {};
  return (
    <Figure label={ctx.t("page.image").replace("{title}", image.alt)} caption={image.title} fit="shrink">
      <ThemeImage light={image.src} dark={image.dark ?? image.src} alt={image.alt} {...size} />
    </Figure>
  );
}

function Diagram({ b, ctx }: { b: Extract<Block, { t: "diagram" }>; ctx: Ctx }) {
  const id = useId();
  return (
    <Figure label={ctx.t("page.diagram").replace("{title}", b.title)} caption={b.title} focus={b.focus}>
      <ThemeImage
        light={b.light}
        dark={b.dark}
        alt={b.title}
        width={b.width}
        height={b.height}
        aria-describedby={b.description ? id : undefined}
        className={diagramMinWidth(b.width)}
      />
      {b.description && <VisuallyHidden id={id}>{b.description}</VisuallyHidden>}
    </Figure>
  );
}

const STACK_COLUMNS = 3;
const PROSE_AVERAGE = 40;
const PROSE_CELL = 90;
const META_CELL = 24;
const MOSTLY_SHORT = 0.75;
const BESIDE_LABEL = 48;

const average = (xs: number[]) => (xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : 0);

// A table of three or more columns whose rows carry prose squeezes that prose into a narrow column, so each row
// becomes an entry at every width: the first cell names it, short columns are its facts, the rest its description.
export function tableAsEntries(b: Extract<Block, { t: "table" }>): boolean {
  if (b.head.length < STACK_COLUMNS) return false;
  return b.head.some((_, j) => {
    if (j === 0) return false;
    const widths = b.rows.map((row) => width(plainText(row[j] ?? [])));
    return average(widths) > PROSE_AVERAGE || Math.max(0, ...widths) > PROSE_CELL;
  });
}

const onlyCode = (xs: Inline[]): string | null => (xs.length === 1 && xs[0]?.t === "code" ? xs[0].v : null);
const JOINER = /^[\s,、，/]*$/u;
// Names alone: code spans, line breaks and the commas between them.
const namesOnly = (xs: Inline[]) => xs.some((x) => x.t === "code") && xs.every((x) => x.t === "code" || x.t === "br" || (x.t === "text" && JOINER.test(x.v)));

// The name an entry leads with: names alone in mono, like parameters, anything else as semibold text.
function EntryName({ c, ctx, as = "div", id }: { c: Inline[]; ctx: Ctx; as?: "div" | "h4"; id?: string }) {
  const mono = namesOnly(c);
  const name = mono
    ? c.map((x, i) => <Fragment key={i}>{x.t === "code" ? codeText(x.v) : x.t === "br" ? <br /> : x.t === "text" ? x.v : null}</Fragment>)
    : withTile(c, inline(c, { ...ctx, size: "body" }));
  return (
    <Text as={as} id={id} variant="body" weight="semibold" mono={mono} className="scroll-mt-24 wrap-break-word">
      {id && !hasLink(c) ? (
        <Link href={`#${id}`} variant="heading">
          {name}
        </Link>
      ) : (
        name
      )}
    </Text>
  );
}

function RowEntries({ b, label, ctx, className }: { b: Extract<Block, { t: "table" }>; label: string; ctx: Ctx; className?: string }) {
  // A column of mostly short values is a fact beside the name; its rare long value wraps there too.
  const meta = b.head.map((h, j) => {
    if (j === 0 || width(plainText(h)) > LONG_HEADER) return false;
    const cells = b.rows.map((row) => row[j] ?? []).filter((c) => c.length > 0);
    return cells.filter((c) => width(plainText(c)) <= META_CELL).length >= cells.length * MOSTLY_SHORT;
  });
  const described = b.head.flatMap((_, j) => (j > 0 && !meta[j] ? [j] : []));
  // A column of short phrases reads on one line after its header; longer prose goes under it.
  const beside = b.head.map((_, j) => {
    const cells = b.rows.map((row) => row[j] ?? []).filter((c) => c.length > 0);
    return cells.filter((c) => width(plainText(c)) <= BESIDE_LABEL).length >= cells.length * MOSTLY_SHORT;
  });
  // One prose column, the last, is the description itself; its header would only repeat what the reader sees.
  const lone = described.length === 1 && described[0] === b.head.length - 1 && average(b.rows.map((row) => width(plainText(row.at(-1) ?? [])))) > PROSE_AVERAGE;
  const small: Ctx = { ...ctx, size: "small" };
  return (
    <ul aria-label={label} className={`flex flex-col gap-20${className ? ` ${className}` : ""}`}>
      {b.rows.map((row, r) => (
        <li key={r} className="flex flex-col gap-20">
          <Separator />
          <div className="flex flex-col gap-8">
            <div className="flex flex-wrap items-baseline gap-x-16 gap-y-4">
              <EntryName c={row[0] ?? []} ctx={ctx} />
              {b.head.map((h, j) =>
                meta[j] && (row[j]?.length ?? 0) > 0 ? (
                  <Text key={j} as="span" variant="small" tone="secondary" className="wrap-break-word">
                    {inline(h, small)}{" "}
                    <Text as="span" variant="small" tone="default">
                      {inline(row[j] ?? [], small)}
                    </Text>
                  </Text>
                ) : null,
              )}
            </div>
            {described.map((j) =>
              (row[j]?.length ?? 0) === 0 ? null : lone ? (
                <Text key={j} as="div" variant={ctx.size} tone={ctx.tone} className="text-pretty wrap-break-word">
                  {inline(row[j] ?? [], ctx)}
                </Text>
              ) : (
                <div key={j} className={beside[j] ? "flex flex-wrap items-baseline gap-x-8" : "flex flex-col gap-2"}>
                  <Text as="div" variant="small" tone="secondary" className="wrap-break-word">
                    {inline(b.head[j] ?? [], small)}
                  </Text>
                  <Text as="div" variant={ctx.size} tone={ctx.tone} className="min-w-0 text-pretty wrap-break-word">
                    {inline(row[j] ?? [], ctx)}
                  </Text>
                </div>
              ),
            )}
          </div>
        </li>
      ))}
    </ul>
  );
}

// A parameter entry, as a reference page writes it: a `####` heading that is one code span, then a meta line
// with ` · ` between its facts, then a description up to the next heading.
interface Entry {
  heading: Extract<Block, { t: "heading" }>;
  meta?: Inline[];
  body: Block[];
}

type Part = { t: "block"; b: Block; i: number } | { t: "entries"; items: Entry[]; i: number };

const isEntryHeading = (b: Block | undefined): b is Extract<Block, { t: "heading" }> => b?.t === "heading" && b.level === 4 && onlyCode(b.c) !== null;
const isMetaLine = (b: Block | undefined): b is Extract<Block, { t: "paragraph" }> =>
  b?.t === "paragraph" && b.c.some((x) => x.t === "text" && x.v.includes(" · "));

export function parts(bs: Block[]): Part[] {
  const out: Part[] = [];
  for (let i = 0; i < bs.length;) {
    const b = bs[i];
    if (!b) break;
    if (!isEntryHeading(b)) {
      out.push({ t: "block", b, i });
      i++;
      continue;
    }
    const entry: Entry = { heading: b, body: [] };
    let j = i + 1;
    if (isMetaLine(bs[j])) entry.meta = (bs[j] as Extract<Block, { t: "paragraph" }>).c;
    if (entry.meta) j++;
    while (j < bs.length && bs[j]?.t !== "heading") entry.body.push(bs[j++] as Block);
    const last = out.at(-1);
    if (last?.t === "entries") last.items.push(entry);
    else out.push({ t: "entries", items: [entry], i });
    i = j;
  }
  return out;
}

function Entries({ items, ctx }: { items: Entry[]; ctx: Ctx }) {
  const body: Ctx = { ...ctx, size: "body" };
  return (
    <div className="flex flex-col gap-20">
      {items.map((e) => (
        <div key={e.heading.id} className="flex flex-col gap-20">
          <Separator />
          <div className="flex flex-col gap-8">
            <div className="flex flex-wrap items-baseline gap-x-16 gap-y-4">
              <EntryName as="h4" id={e.heading.id} c={e.heading.c} ctx={ctx} />
              {e.meta && (
                <Text as="p" variant="small" tone="secondary" className="text-pretty wrap-break-word">
                  {inline(e.meta, { ...ctx, size: "small" })}
                </Text>
              )}
            </div>
            {e.body.length > 0 && <div className="flex min-w-0 flex-col gap-12">{blocks(e.body, body)}</div>}
          </div>
        </div>
      ))}
    </div>
  );
}

function Item({ item, ordered, n, ctx }: { item: ListItem; ordered: boolean; n: number; ctx: Ctx }) {
  const first = item.c[0];
  const name = first && "c" in first && first.t === "paragraph" ? plainText(first.c) : ctx.t("page.task");
  return (
    <li className="flex gap-12">
      {item.task ? (
        <span className="flex shrink-0 items-center">
          <Checkbox checked={!!item.checked} readOnly aria-label={name} />
        </span>
      ) : ordered ? (
        <Text as="span" aria-hidden variant={ctx.size} tone="tertiary" tabular className="min-w-20 shrink-0 text-right">
          {n}
        </Text>
      ) : (
        <Text as="span" aria-hidden variant={ctx.size} className="flex w-12 shrink-0 items-center self-start">
          {"\u200b"}
          <Separator tone="marker" className="w-12" />
        </Text>
      )}
      <div className="flex min-w-0 flex-1 flex-col gap-8">{blocks(item.c, ctx)}</div>
    </li>
  );
}

function block(b: Block, i: number, ctx: Ctx): ReactNode {
  switch (b.t) {
    case "heading": {
      const variant = b.level === 2 ? "title" : b.level === 3 ? "title-sm" : b.level === 4 ? "body-lg" : "body";
      const space = b.level === 2 ? "mt-40" : b.level === 3 ? "mt-20" : "mt-8";
      return (
        <Text
          key={i}
          as={`h${b.level}`}
          id={b.id}
          variant={variant}
          weight="semibold"
          className={`${space} scroll-mt-24 text-balance wrap-break-word first:mt-0`}
        >
          {b.step !== undefined && (
            <>
              {/* Read as "1. Install Kaeso", as On this page writes it: browsers join the number and the text without a space. */}
              <Text as="span" variant={variant} weight="semibold" tone="tertiary" tabular aria-hidden="true" className="me-12">
                {b.step}
              </Text>
              <VisuallyHidden>{`${b.step}.`}</VisuallyHidden>
            </>
          )}
          {hasLink(b.c) ? (
            inline(b.c, ctx)
          ) : (
            <Link href={`#${b.id}`} variant="heading">
              {inline(b.c, ctx)}
            </Link>
          )}
        </Text>
      );
    }
    case "paragraph":
      return (
        <Text key={i} as={b.tight ? "div" : "p"} variant={ctx.size} weight="regular" tone={ctx.tone} className="text-pretty wrap-break-word">
          {inline(b.c, ctx)}
        </Text>
      );
    case "list": {
      const Tag = b.ordered ? "ol" : "ul";
      return (
        <Tag key={i} className="flex flex-col gap-8" {...(b.ordered && b.start !== 1 ? { start: b.start } : {})}>
          {b.items.map((item, j) => (
            <Item key={j} item={item} ordered={b.ordered} n={b.start + j} ctx={ctx} />
          ))}
        </Tag>
      );
    }
    case "links":
      return <LinkCards key={i} items={b.items} ctx={ctx} />;
    case "codegroup":
      return <CodeGroup key={i} tabs={b.tabs} collapsed={b.collapsed} />;
    case "code":
      return (
        <CodeBlock
          key={i}
          code={b.code}
          lang={b.lang}
          collapseAfter={b.collapsed ? COLLAPSED : 0}
          wrap={b.wrap ?? "phone"}
          {...(b.title ? { title: b.title } : {})}
        />
      );
    case "quote":
      return (
        <blockquote key={i} className="flex gap-16">
          <Separator orientation="vertical" tone="ink" />
          <div className="flex min-w-0 flex-1 flex-col gap-12">{blocks(b.c, { ...ctx, tone: "secondary" })}</div>
        </blockquote>
      );
    case "callout": {
      const c = CALLOUT[b.kind];
      return (
        <Banner key={i} tone={c.tone} title={ctx.t(c.key)}>
          {b.c.length > 0 && <div className="flex flex-col gap-8">{blocks(b.c, { ...ctx, size: "body", tone: "default" })}</div>}
        </Banner>
      );
    }
    case "table": {
      const cell: Ctx = { ...ctx, size: "body", tone: "default", cell: true };
      const columns = b.head.map(plainText).join(LIST_SEPARATOR[ctx.locale]);
      const label = ctx.tableLabel ?? ctx.t("page.table").replace("{columns}", columns);
      const entryCtx: Ctx = { ...ctx, size: "body", tone: "default" };
      if (tableAsEntries(b)) return <RowEntries key={i} b={b} label={label} ctx={entryCtx} />;
      const short = shortColumns(b.rows, b.head.length);
      const ctxOf = (c: Inline[]) => (c.some((x) => x.t === "br") ? { ...cell, whole: true } : cell);
      const stacked = b.head.length >= STACK_COLUMNS;
      return (
        <Fragment key={i}>
          <ScrollArea orientation="horizontal" aria-label={label} {...(stacked ? { className: "max-sm:hidden" } : {})}>
            <Table density={b.head.length >= MANY_COLUMNS ? "compact" : "default"}>
              <Table.Head>
                <Table.Row>
                  {b.head.map((c, j) => (
                    <Table.HeaderCell key={j} align={b.align[j] ?? "start"} wrap={width(plainText(c)) > LONG_HEADER}>
                      {inline(c, cell)}
                    </Table.HeaderCell>
                  ))}
                </Table.Row>
              </Table.Head>
              <Table.Body>
                {b.rows.map((row, r) => (
                  <Table.Row key={r}>
                    {row.map((c, j) => (
                      <Table.Cell
                        key={j}
                        align={b.align[j] ?? "start"}
                        className={`align-top ${short[j] ? "whitespace-nowrap" : b.head.length >= NARROW_CELLS ? "min-w-120" : "min-w-140"}`}
                      >
                        {j === 0 ? withTile(c, inline(c, ctxOf(c))) : inline(c, ctxOf(c))}
                      </Table.Cell>
                    ))}
                  </Table.Row>
                ))}
              </Table.Body>
            </Table>
          </ScrollArea>
          {stacked && <RowEntries b={b} label={label} ctx={entryCtx} className="sm:hidden" />}
        </Fragment>
      );
    }
    case "figure":
      return <ImageFigure key={i} image={b.image} ctx={ctx} />;
    case "diagram":
      return <Diagram key={i} b={b} ctx={ctx} />;
    case "rule":
      return <Separator key={i} className="my-8" />;
  }
}

function blocks(bs: Block[], ctx: Ctx): ReactNode[] {
  return bs.map((b, i) => block(b, i, ctx));
}

// Each table is a landmark named after its columns. Tables that share columns are named after
// their section as well (its heading under the page's last h2), then numbered if that isn't
// enough, so no two landmarks on a page share a name.
function tableLabels(bs: Block[], t: Translate, locale: Locale): Map<number, string> {
  const tables: { i: number; base: string; columns: string; section: string | undefined }[] = [];
  let h2: string | undefined;
  let section: string | undefined;
  bs.forEach((b, i) => {
    if (b.t === "heading") {
      const text = plainText(b.c);
      if (b.level === 2) h2 = text;
      section = b.level === 2 || !h2 ? text : `${h2} › ${text}`;
    } else if (b.t === "table") {
      const columns = b.head.map(plainText).join(LIST_SEPARATOR[locale]);
      tables.push({ i, columns, base: t("page.table").replace("{columns}", columns), section });
    }
  });
  const count = (xs: string[], x: string) => xs.filter((y) => y === x).length;
  const columns = tables.map((x) => x.columns);
  const named = tables.map((x) =>
    count(columns, x.columns) > 1 && x.section ? t("page.tableIn").replace("{table}", x.base).replace("{section}", x.section) : x.base,
  );
  const labels = new Map<number, string>();
  tables.forEach((x, n) => {
    const name = named[n] ?? x.base;
    const nth = named.slice(0, n + 1).filter((y) => y === name).length;
    const label = count(named, name) > 1 && nth > 1 ? `${name} (${nth})` : name;
    if (label !== x.base) labels.set(x.i, label);
  });
  return labels;
}

export function Markdown({ blocks: bs, className, lang }: { blocks: Block[]; className?: string; lang?: string | undefined }) {
  const t = useText();
  const locale = useSiteLocale();
  const labels = tableLabels(bs, t, locale);
  return (
    <div lang={lang} className={`flex min-w-0 flex-col gap-16${className ? ` ${className}` : ""}`}>
      {parts(bs).map((part) => {
        const ctx: Ctx = { size: "body-lg", tone: "default", t, locale };
        if (part.t === "entries") return <Entries key={part.i} items={part.items} ctx={ctx} />;
        const tableLabel = labels.get(part.i);
        return block(part.b, part.i, tableLabel ? { ...ctx, tableLabel } : ctx);
      })}
    </div>
  );
}
