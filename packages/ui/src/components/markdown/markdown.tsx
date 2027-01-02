import { Fragment, forwardRef, memo, useMemo, useRef, useState, type MouseEvent, type ReactNode } from "react";
import { Lexer, Tokenizer, type Token, type Tokens } from "marked";
import { cn } from "@logicplanes/taso/utils";
import { safeHref } from "../../utils/safe-href.js";
import { useUiText } from "@logicplanes/taso/i18n";
import { icons } from "../../icons/vocabulary.js";
import { Icon } from "@logicplanes/taso/icon";
import { Button } from "@logicplanes/taso/button";
import { Code } from "@logicplanes/taso/code";
import { CodeBlock, resolveCodeLang } from "@logicplanes/taso/code-block";
import { Link } from "@logicplanes/taso/link";
import { Separator } from "@logicplanes/taso/separator";
import { Table } from "@logicplanes/taso/table";
import { Text } from "@logicplanes/taso/text";
import { finishBlock } from "./unfinished.js";

export { safeHref };

export const KAESO_MARKDOWN_VARIANTS = {
  size: {
    lg: { classes: "gap-16 text-body-lg", description: "A model's answer, where reading it is all one does" },
    body: { classes: "gap-16 text-body", description: "Beside other things: a logged message, a prompt, a README (default)" },
    small: { classes: "gap-12 text-small", description: "What stands under something else: release notes, reasoning, a reason" },
  },
  tone: {
    default: { classes: "text-fg", description: "What one came to read (default)" },
    secondary: { classes: "text-fg-secondary", description: "What one reads second, such as the thinking before an answer" },
  },
} as const;
export const KAESO_MARKDOWN_DEFAULT_VARIANTS = { size: "body", tone: "default" } as const;

export type MarkdownSize = keyof typeof KAESO_MARKDOWN_VARIANTS.size;
export type MarkdownTone = keyof typeof KAESO_MARKDOWN_VARIANTS.tone;

export interface MarkdownProps {
  text: string;
  size?: MarkdownSize | undefined;
  tone?: MarkdownTone | undefined;
  headingLevel?: 1 | 2 | 3 | 4 | 5 | 6 | undefined;
  collapseAfter?: number | undefined;
  streaming?: boolean | undefined;
  wrapCode?: boolean | undefined;
  trailing?: ReactNode | undefined;
  pictures?: ((href: string) => string | undefined) | undefined;
  className?: string | undefined;
}

interface Ctx {
  wrap: boolean;
  size: MarkdownSize;
  level: number;
  trailing: ReactNode;
  pictures?: MarkdownProps["pictures"] | undefined;
}

function lexer() {
  const tokenizer = new Tokenizer();
  tokenizer.html = () => undefined;
  tokenizer.tag = () => undefined;
  tokenizer.def = () => undefined;
  return new Lexer({ gfm: true, breaks: true, tokenizer });
}

let cache: Map<string, Token[]> | undefined;

export function lexMarkdown(text: string, options: { cache?: boolean | undefined } = {}): Token[] {
  if (options.cache === false) return lexer().lex(text);
  cache ??= new Map();
  const hit = cache.get(text);
  if (hit) return hit;
  const tokens = lexer().lex(text);
  if (cache.size >= 64) cache.delete(cache.keys().next().value ?? "");
  cache.set(text, tokens);
  return tokens;
}

// A later line can still change the last block (a setext underline, a table's delimiter row) and
// join the one before it across a blank line (the next item of a list), so both are lexed again.
const RELEXED = 2;

/**
 * Tokens for `text` that grows from `before`: the blocks that can no longer change are kept and
 * only the end is lexed again, so a streaming reply costs the length of its last blocks per
 * update instead of its whole length. Any other change lexes the text whole.
 */
export function extendMarkdown(before: { text: string; tokens: Token[] } | null, text: string): Token[] {
  if (!before || !text.startsWith(before.text) || text.includes("\r")) return lexer().lex(text);
  const { tokens } = before;
  let keep = tokens.length;
  for (let found = 0; keep > 0 && found < RELEXED;) if (tokens[--keep]?.type !== "space") found++;
  if (keep === 0) return lexer().lex(text);
  const kept = tokens.slice(0, keep);
  const prefix = kept.map((t) => t.raw).join("");
  if (!before.text.startsWith(prefix)) return lexer().lex(text);
  return [...kept, ...lexer().lex(text.slice(prefix.length))];
}

export function previewMarkdown(text: string, limit: number): string {
  if (text.length <= limit) return text;
  // The paragraph's end that lies nearest, before or behind: a text cut two words before its full stop looks broken.
  const before = text.lastIndexOf("\n\n", limit);
  const behind = text.indexOf("\n\n", limit);
  if (behind >= 0 && behind < limit * 1.5 && (before <= limit / 2 || behind - limit < limit - before)) return text.slice(0, behind);
  if (before > limit / 2) return text.slice(0, before);
  const line = text.lastIndexOf("\n", limit);
  if (line > limit / 2) return text.slice(0, line);
  const space = text.lastIndexOf(" ", limit);
  return `${text.slice(0, space > limit / 2 ? space : limit).trimEnd()}…`;
}

// Every link in such a text leads outside, so an arrow behind each of them says nothing.
function ExternalLink({ href, title, children }: { href: string; title?: string | null | undefined; children: ReactNode }) {
  return (
    <Link
      href={href}
      external
      mark={false}
      target="_blank"
      rel="noopener noreferrer nofollow"
      {...(title ? { title } : {})}
      className="max-w-full wrap-anywhere"
    >
      {children}
    </Link>
  );
}

// The one mark for a new line that a table's cell has; everywhere else HTML stays text.
const BR = /<br\s*\/?>/i;

function inline(tokens: Token[] | undefined, cell = false): ReactNode[] {
  return (tokens ?? []).map((t, i) => {
    switch (t.type) {
      case "text":
        if ("tokens" in t && t.tokens) return <span key={i}>{inline(t.tokens, cell)}</span>;
        if (!cell || !BR.test(t.text)) return t.text;
        return (t.text as string).split(BR).map((line, n) => (
          <Fragment key={`${i}.${n}`}>
            {n > 0 && <br />}
            {line}
          </Fragment>
        ));
      case "escape":
        return t.text;
      case "strong":
        return (
          <strong key={i} className="font-semibold">
            {inline(t.tokens, cell)}
          </strong>
        );
      case "em":
        return <em key={i}>{inline(t.tokens, cell)}</em>;
      case "del":
        return <del key={i}>{inline(t.tokens, cell)}</del>;
      case "codespan":
        return <Code key={i}>{t.text}</Code>;
      case "br":
        return <br key={i} />;
      case "link": {
        const link = t as Tokens.Link;
        const href = safeHref(link.href);
        return href ? (
          <ExternalLink key={i} href={href} title={link.title}>
            {inline(link.tokens, cell)}
          </ExternalLink>
        ) : (
          <span key={i}>{inline(link.tokens, cell)}</span>
        );
      }
      case "image": {
        const image = t as Tokens.Image;
        const href = safeHref(image.href);
        const label = image.text || image.href;
        return href ? (
          <ExternalLink key={i} href={href} title={image.title}>
            {label}
          </ExternalLink>
        ) : (
          label
        );
      }
      case "checkbox":
        return null;
      default:
        return t.raw;
    }
  });
}

type Mark = "-" | "x" | " " | `${number}.`;

/** Hangs before the item's first line. The signs are for what one copies: marked and pasted, a list stays one. */
function Marker({ mark, room }: { mark: Mark; room: Room }) {
  const t = useUiText();
  if (mark === "-")
    return (
      <span aria-hidden data-marker className={MARKER}>
        <span className="sr-only">-</span>
        <span className="inline-block h-1 w-12 bg-fg-tertiary align-middle forced-line" />{" "}
      </span>
    );
  if (mark === "x" || mark === " ")
    return (
      <span role="img" aria-label={mark === "x" ? t("markdown.taskDone", "Done") : t("markdown.taskOpen", "Not done")} className={MARKER}>
        <span className="sr-only">{`[${mark}]`}</span>
        <span
          className={cn(
            "inline-flex size-14 items-center justify-center rounded-checkbox align-middle forced-colors:-outline-offset-1 forced-colors:outline",
            mark === "x" ? "bg-ink text-on-ink" : "shadow-selector",
          )}
        >
          {mark === "x" && <Icon icon={icons.check} size="xs" className="size-12" />}
        </span>{" "}
      </span>
    );
  return <span className={cn("absolute start-0 pe-6 text-end whitespace-pre text-fg-secondary tabular", room.mark)}>{`${mark} `}</span>;
}
const MARKER = "absolute start-0 whitespace-pre";

// For numbers of one, two and three figures.
const ROOM = [
  { item: "ps-24", mark: "w-24" },
  { item: "ps-32", mark: "w-32" },
  { item: "ps-40", mark: "w-40" },
] as const;
type Room = (typeof ROOM)[number];

const isWords = (t: Token | undefined) => t?.type === "text" || t?.type === "paragraph";

interface ItemProps {
  item: Tokens.ListItem;
  mark: Mark;
  room: Room;
  ctx: Ctx;
}

const Item = memo(
  function Item({ item, mark, room, ctx }: ItemProps) {
    const [first, ...rest] = item.tokens.filter((t) => t.type !== "checkbox" && t.type !== "space");
    const words = isWords(first);
    const more = words ? rest : first ? [first, ...rest] : rest;
    // The first line stands in the item itself: in a block of its own it would be copied without its mark.
    return (
      <li dir="auto" className={cn("relative", room.item)}>
        <Marker mark={mark} room={room} />
        {words && inline((first as Tokens.Text).tokens ?? [first as Token])}
        {words && !more.length && ctx.trailing}
        {more.length > 0 && <div className={cn("flex flex-col gap-8", words && "mt-8")}>{blocks(more, ctx)}</div>}
      </li>
    );
  },
  (a, b) => a.item.raw === b.item.raw && a.mark === b.mark && a.room === b.room && sameCtx(a.ctx, b.ctx),
);

function List({ list, ctx }: { list: Tokens.List; ctx: Ctx }) {
  const Tag = list.ordered ? "ol" : "ul";
  const start = typeof list.start === "number" ? list.start : 1;
  const last = list.items.length - 1;
  const room = ROOM[list.ordered ? Math.min(String(start + last).length, 3) - 1 : 0]!;
  return (
    // Safari takes a list without the browser's own marks for none, unless it says so itself.
    <Tag role="list" className="flex flex-col gap-8">
      {list.items.map((item, i) => (
        <Item
          key={i}
          item={item}
          room={room}
          mark={item.task ? (item.checked ? "x" : " ") : list.ordered ? `${start + i}.` : "-"}
          ctx={i === last || !ctx.trailing ? ctx : { ...ctx, trailing: null }}
        />
      ))}
    </Tag>
  );
}

const HEADING_ROOM = { lg: "mt-16", body: "mt-12", small: "mt-8" } as const;
const HEADING = {
  lg: ["title", "title-sm", "body-lg", "body-lg"],
  body: ["title-sm", "body-lg", "body", "body"],
  small: ["body-lg", "body", "small", "small"],
} as const;

function block(t: Token, ctx: Ctx): ReactNode {
  const tail = ctx.trailing;
  switch (t.type) {
    case "space":
      return null;
    case "heading": {
      const h = t as Tokens.Heading;
      const step = Math.min(3, h.depth - 1);
      const variant = HEADING[ctx.size][step]!;
      const level = Math.min(6, h.depth + ctx.level - 1) as 1 | 2 | 3 | 4 | 5 | 6;
      return (
        <Text
          as={`h${level}`}
          variant={variant}
          dir="auto"
          weight={step === 3 ? "medium" : "semibold"}
          tone="inherit"
          className={cn("-mb-4 first:mt-0", HEADING_ROOM[ctx.size])}
        >
          {inline(h.tokens)}
          {tail}
        </Text>
      );
    }
    case "paragraph":
    case "text": {
      const [only, more] = (t as Tokens.Paragraph).tokens ?? [];
      const picture = only?.type === "image" && !more && ctx.pictures?.((only as Tokens.Image).href);
      if (picture) return <img src={picture} alt={(only as Tokens.Image).text} decoding="async" className="block h-auto w-full rounded-well" />;
      return (
        <p dir="auto">
          {inline((t as Tokens.Paragraph).tokens ?? [t])}
          {tail}
        </p>
      );
    }
    case "list":
      return <List list={t as Tokens.List} ctx={ctx} />;
    case "code":
      return (
        <div data-wide="">
          <CodeBlock code={(t as Tokens.Code).text} lang={resolveCodeLang((t as Tokens.Code).lang)} wrap={ctx.wrap} />
        </div>
      );
    case "blockquote":
      return (
        <blockquote className="flex gap-16">
          <span aria-hidden className="w-2 shrink-0 self-stretch bg-fg forced-line" />
          <div className="flex min-w-0 flex-1 flex-col gap-8 text-fg-secondary">{blocks((t as Tokens.Blockquote).tokens, ctx)}</div>
        </blockquote>
      );
    case "hr":
      return (
        <div>
          <Separator tone="default" className="my-8" />
        </div>
      );
    case "table": {
      const table = t as Tokens.Table;
      const align = (a: Tokens.TableCell["align"]) => (a === "right" ? "end" : "start");
      return (
        <div data-wide="">
          <Table className={ctx.size === "small" ? "text-small" : undefined}>
            <Table.Head>
              <Table.Row>
                {table.header.map((c, j) => (
                  <Table.HeaderCell key={j} align={align(c.align)}>
                    {inline(c.tokens, true)}
                  </Table.HeaderCell>
                ))}
              </Table.Row>
            </Table.Head>
            <Table.Body>
              {table.rows.map((row, r) => (
                <Table.Row key={r}>
                  {row.map((c, j) => (
                    <Table.Cell key={j} align={align(c.align)} className={c.text.length <= 24 ? "whitespace-nowrap" : undefined}>
                      {inline(c.tokens, true)}
                    </Table.Cell>
                  ))}
                </Table.Row>
              ))}
            </Table.Body>
          </Table>
        </div>
      );
    }
    default:
      return (
        <p dir="auto" className="whitespace-pre-wrap">
          {t.raw}
          {tail}
        </p>
      );
  }
}

const sameCtx = (a: Ctx, b: Ctx) => a.size === b.size && a.wrap === b.wrap && a.level === b.level && a.trailing === b.trailing && a.pictures === b.pictures;

const Block = memo(
  function Block({ token, ctx }: { token: Token; ctx: Ctx }) {
    return <>{block(token, ctx)}</>;
  },
  (a, b) => a.token.raw === b.token.raw && sameCtx(a.ctx, b.ctx),
);

function blocks(tokens: Token[], ctx: Ctx): ReactNode[] {
  let last = tokens.length - 1;
  while (last > 0 && tokens[last]?.type === "space") last--;
  return tokens.map((t, i) => <Block key={i} token={t} ctx={i === last || !ctx.trailing ? ctx : { ...ctx, trailing: null }} />);
}

function finished(tokens: Token[]): Token[] {
  const last = tokens.at(-1);
  if (!last || last.type === "space") return tokens;
  const raw = finishBlock(last);
  return raw === last.raw ? tokens : [...tokens.slice(0, -1), ...lexer().lex(raw)];
}

export const Markdown = forwardRef<HTMLDivElement, MarkdownProps>(function Markdown(
  { text, size = "body", tone = "default", headingLevel = 3, collapseAfter = 24_000, streaming = false, wrapCode = false, trailing, pictures, className },
  ref,
) {
  const [all, setAll] = useState(false);
  const t = useUiText();
  const long = !streaming && collapseAfter > 0 && text.length > collapseAfter;
  const shown = long && !all ? previewMarkdown(text, Math.round(collapseAfter * 0.66)) : text;
  const streamed = useRef<{ text: string; tokens: Token[] } | null>(null);
  const tokens = useMemo(() => {
    const out = streaming ? extendMarkdown(streamed.current, shown) : lexMarkdown(shown);
    streamed.current = streaming ? { text: shown, tokens: out } : null;
    if (streaming) return finished(out);
    let end = out.length;
    if (shown !== text) while (end > 1 && ["space", "heading", "hr"].includes(out[end - 1]?.type ?? "")) end--;
    return out.slice(0, end);
  }, [shown, text, streaming]);
  const ctx = useMemo<Ctx>(
    () => ({ size, wrap: wrapCode, level: headingLevel, trailing: trailing ?? null, pictures }),
    [size, wrapCode, headingLevel, trailing, pictures],
  );
  const showAll = (e: MouseEvent<HTMLElement>) => {
    // The button goes, so the block the text goes on from takes the focus.
    const from = e.currentTarget.parentElement?.previousElementSibling;
    if (from instanceof HTMLElement) {
      from.tabIndex = -1;
      from.focus({ preventScroll: true });
    }
    setAll(true);
  };
  return (
    <div
      ref={ref}
      className={cn(
        "markdown-blocks flex min-w-0 flex-col font-regular wrap-break-word",
        KAESO_MARKDOWN_VARIANTS.size[size].classes,
        "leading-read",
        KAESO_MARKDOWN_VARIANTS.tone[tone].classes,
        className,
      )}
    >
      {blocks(tokens, ctx)}
      {long && !all && (
        <div>
          <Button size="sm" variant="secondary" onClick={showAll}>
            {t("markdown.showAllCharacters", "Show all {count} characters", { count: text.length })}
          </Button>
        </div>
      )}
    </div>
  );
});
Markdown.displayName = "Markdown";
