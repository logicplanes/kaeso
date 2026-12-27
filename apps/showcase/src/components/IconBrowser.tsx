import type * as React from "react";
import { Fragment, useEffect, useId, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import {
  Button,
  Empty,
  Icon,
  Input,
  PortalContainer,
  Segmented,
  Sheet,
  ThemeProvider,
  TooltipProvider,
  cn,
  icons,
  useCopy,
  type IconName,
} from "@logicplanes/kaeso-ui";
import { findIcons, type IconEntry, type IconGroup } from "~/lib/icon-search";
import { DocsLocale, docsText, useDocsLang } from "~/lib/locale";

const FIRST = "key";
const SIZES = ["xs", "sm", "md", "lg", "xl"] as const;
const PIXELS = { xs: 14, sm: 16, md: 18, lg: 20, xl: 24 };
/** From here on the chosen icon stands beside the others; narrower it comes in a sheet. */
const BESIDE = "(min-width: 1024px)";

/** How every drawing begins, for the moment before the page can read it. */
const FILE = '<svg xmlns="http://www.w3.org/2000/svg"';

const drawing = (name: string) => icons[name as IconName];
const useText = () => {
  const { lang } = useDocsLang();
  return (english: string) => docsText(lang, english);
};

export default function IconBrowser(props: { groups: IconGroup[] }) {
  return (
    <DocsLocale>
      <ThemeProvider>
        <TooltipProvider>
          <PortalContainer>
            <Browser {...props} />
          </PortalContainer>
        </TooltipProvider>
      </ThemeProvider>
    </DocsLocale>
  );
}

function Browser({ groups }: { groups: IconGroup[] }) {
  const t = useText();
  const [query, setQuery] = useState("");
  const [filled, setFilled] = useState(false);
  const [name, setName] = useState(FIRST);
  // What is typed leads to its nearest find, until somebody picks another one.
  const [typing, setTyping] = useState(false);
  // Beside the icons one is always shown. On a phone none is chosen before somebody presses it.
  const [picked, setPicked] = useState(false);
  const beside = useBeside();
  const [sheet, setSheet] = useState(false);
  const grid = useRef<HTMLDivElement>(null);
  const all = useMemo(() => new Map(groups.flatMap((g) => g.icons).map((icon) => [icon.name, icon])), [groups]);
  const found = useMemo(() => findIcons(groups, query), [groups, query]);
  const shown = found.flatMap((g) => g.icons);
  const chosen = (typing ? undefined : shown.find((icon) => icon.name === name)) ?? shown[0] ?? all.get(name);

  // Safari refuses addresses that change too often, as they would while an arrow key is held.
  const later = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(later.current), []);
  const address = (hash: string) => {
    clearTimeout(later.current);
    later.current = setTimeout(() => history.replaceState(history.state, "", `${location.pathname}${location.search}${hash}`), 150);
  };
  const search = (next: string) => {
    setQuery(next);
    setTyping(next.trim() !== "");
  };
  const choose = (next: string) => {
    setName(next);
    setTyping(false);
    setPicked(true);
    address(`#${next}`);
  };
  useEffect(() => {
    const follow = () => {
      const asked = location.hash.slice(1);
      if (!all.has(asked)) return;
      setName(asked);
      setPicked(true);
      if (!matchMedia(BESIDE).matches) setSheet(true);
    };
    follow();
    window.addEventListener("hashchange", follow);
    return () => window.removeEventListener("hashchange", follow);
  }, [all]);

  const cells = () => [...(grid.current?.querySelectorAll<HTMLElement>("[role=radio]") ?? [])];
  const onSearchKey = (e: React.KeyboardEvent) => {
    if ((e.key !== "ArrowDown" && e.key !== "Enter") || e.nativeEvent.isComposing) return;
    const first = cells().find((cell) => cell.tabIndex === 0);
    if (!first) return;
    e.preventDefault();
    first.focus();
    choose(first.id);
  };
  const onGridKey = (e: React.KeyboardEvent) => {
    if (e.altKey || e.ctrlKey || e.metaKey) return;
    const list = cells();
    const at = list.indexOf(e.target as HTMLElement);
    const next = at < 0 ? undefined : neighbour(list, at, e.key);
    if (!next) return;
    e.preventDefault();
    next.focus();
    choose(next.id);
  };

  return (
    <div className="flex items-start gap-40">
      {/* The room beside it is kept while the page is still being read in: what stands there comes last. */}
      <div className="min-w-0 flex-1 lg:max-w-[calc(100%-320px)]">
        <div className="sticky top-0 z-10 -mx-8 flex items-center gap-8 bg-panel px-8 py-12">
          <div className="min-w-0 flex-1">
            <Input
              type="search"
              size="sm"
              aria-label={t("Search icons")}
              placeholder={t("Name or meaning")}
              value={query}
              onChange={(e) => search(e.target.value)}
              onClear={() => search("")}
              onKeyDown={onSearchKey}
            />
          </div>
          <Segmented
            size="sm"
            aria-label={t("Form")}
            value={filled ? "filled" : "outline"}
            onValueChange={(form) => setFilled(form === "filled")}
            options={[
              { value: "outline", label: t("Outline") },
              { value: "filled", label: t("Filled") },
            ]}
          />
        </div>
        <p role="status" className="sr-only">
          {query.trim() && (shown.length ? t("{count} icons").replace("{count}", String(shown.length)) : t("No icon stands for that"))}
        </p>
        <div ref={grid} role="radiogroup" aria-label={t("Icons")} onKeyDown={onGridKey}>
          {found.map((group) => (
            <section key={group.title} className="mt-28 first:mt-12">
              <h2 className="text-title-sm font-semibold text-fg">{group.title}</h2>
              <div className="mt-12 -mx-8 grid grid-cols-3 gap-4 sm:grid-cols-4 xl:grid-cols-5 2xl:grid-cols-6">
                {group.icons.map((icon) => (
                  <button
                    key={icon.name}
                    id={icon.name}
                    type="button"
                    role="radio"
                    aria-checked={icon === chosen && (picked || beside)}
                    aria-label={`${icon.name}: ${icon.says}`}
                    tabIndex={icon === chosen ? 0 : -1}
                    onClick={() => {
                      choose(icon.name);
                      if (!matchMedia(BESIDE).matches) setSheet(true);
                    }}
                    className={cn(
                      "flex h-96 min-w-0 scroll-my-64 cursor-pointer flex-col items-center gap-12 rounded-group px-4 pt-24 text-fg transition-control focus-ring-inset",
                      icon === chosen && picked ? "bg-fill-2 hover:bg-fill-3" : "hover:bg-fill-1 active:bg-fill-2",
                      icon === chosen && "lg:bg-fill-2 lg:hover:bg-fill-3",
                    )}
                  >
                    <Icon icon={drawing(icon.name)} size="lg" filled={filled} />
                    {/* Where a name is too long for its column it goes on under itself at a capital, whole. */}
                    <span className="w-full text-center text-caption text-fg-secondary">
                      {icon.name.split(/(?=[A-Z])/).map((part, i) => (
                        <Fragment key={part}>
                          {i > 0 && <wbr />}
                          {part}
                        </Fragment>
                      ))}
                    </span>
                  </button>
                ))}
              </div>
            </section>
          ))}
          {!shown.length && (
            <div className="mt-28">
              <Empty size="sm" title={t("No icon stands for that")} description={t("Try what it means, such as “archive”, or what another set calls it.")} />
            </div>
          )}
        </div>
      </div>
      {chosen && (
        <>
          <aside
            aria-label={t("The chosen icon")}
            className="sticky top-12 mt-12 hidden max-h-[calc(100dvh-24px)] w-280 shrink-0 overflow-y-auto overscroll-contain rounded-group scrollbar-quiet lg:block"
          >
            <Details icon={chosen} filled={filled} heading />
          </aside>
          <Sheet
            open={sheet}
            onOpenChange={(open) => {
              setSheet(open);
              if (!open) address("");
            }}
            side="bottom"
            title={chosen.name}
          >
            <Details icon={chosen} filled={filled} />
          </Sheet>
        </>
      )}
    </div>
  );
}

const onWidth = (change: () => void) => {
  const query = matchMedia(BESIDE);
  query.addEventListener("change", change);
  return () => query.removeEventListener("change", change);
};
const useBeside = () =>
  useSyncExternalStore(
    onWidth,
    () => matchMedia(BESIDE).matches,
    () => false,
  );

/** The icon an arrow key leads to: beside this one, or the nearest in the row over or under it. */
function neighbour(list: HTMLElement[], at: number, key: string): HTMLElement | undefined {
  if (key === "ArrowRight") return list[at + 1];
  if (key === "ArrowLeft") return list[at - 1];
  if (key === "Home") return list[0];
  if (key === "End") return list.at(-1);
  if (key !== "ArrowDown" && key !== "ArrowUp") return undefined;
  const here = list[at]?.getBoundingClientRect();
  if (!here) return undefined;
  const boxes = list.map((cell) => ({ cell, box: cell.getBoundingClientRect() }));
  const beyond = boxes.filter(({ box }) => (key === "ArrowDown" ? box.top > here.top : box.top < here.top));
  const row = key === "ArrowDown" ? beyond[0]?.box.top : beyond.at(-1)?.box.top;
  const off = (box: DOMRect) => Math.abs(box.left - here.left);
  return beyond.filter(({ box }) => box.top === row).sort((a, b) => off(a.box) - off(b.box))[0]?.cell;
}

function Details({ icon, filled, heading = false }: { icon: IconEntry; filled: boolean; heading?: boolean }) {
  const t = useText();
  const data = drawing(icon.name);
  const source = useRef<SVGSVGElement>(null);
  const [svg, setSvg] = useState("");
  useLayoutEffect(() => setSvg(source.current ? standalone(source.current, icon.name) : ""), [icon.name, filled]);
  const here = data.some((shape) => shape[2] === "body")
    ? t("Filled: you are here")
    : data.some(([, attrs]) => attrs.stroke !== "none")
      ? t("Only lines: bolder where you are")
      : t("The same where you are");
  const jsx = `<Icon icon={icons.${icon.name}}${filled ? " filled" : ""} />`;
  return (
    <div className="flex flex-col gap-20 pb-4">
      <Stage icon={icon} filled={filled} />
      <div className="flex flex-col gap-4">
        {heading && <h2 className="text-title-sm font-semibold text-fg">{icon.name}</h2>}
        <p className="text-body text-fg text-pretty">{icon.says}</p>
        {icon.where && <p className="text-small text-fg-secondary text-pretty">{icon.where}</p>}
        {icon.also.length > 0 && (
          <p className="text-small text-fg-secondary text-pretty">
            {t("Elsewhere:")} {icon.also.join(", ")}
          </p>
        )}
      </div>
      <div className="flex flex-col rounded-group bg-fill-1 py-6">
        <Take label={t("Name")} text={`icons.${icon.name}`} />
        <Take label="JSX" text={`import { Icon, icons } from "@logicplanes/kaeso-ui";\n\n${jsx}`} shown={jsx} />
        <Take label="SVG" text={svg} shown={svg || FILE} />
      </div>
      <div className="flex flex-col gap-12 rounded-group p-16 shadow-ring">
        <div className="flex items-end justify-between">
          {SIZES.map((size) => (
            <span key={size} className="flex flex-col items-center gap-8 text-fg">
              <Icon ref={size === "sm" ? source : undefined} icon={data} size={size} filled={filled} />
              <span className="text-caption text-fg-secondary tabular">{PIXELS[size]}</span>
            </span>
          ))}
        </div>
        <div className="flex flex-col gap-2 text-body text-fg">
          <span className="flex h-32 items-center gap-8 px-8">
            <Icon icon={data} className="text-fg-secondary" />
            <span className="truncate">{t("Beside a word")}</span>
          </span>
          <span className="flex h-32 items-center gap-8 rounded-item bg-fill-2 px-8">
            <Icon icon={data} filled />
            <span className="truncate">{here}</span>
          </span>
        </div>
      </div>
    </div>
  );
}

interface Measures {
  box: { x: number; y: number; width: number; height: number };
  /** How wide its lines are; none where it has only shapes. */
  line: number | undefined;
}

/** The room an icon's shapes take with their lines, in units of the grid. The browser measures only to the middle of a line. */
function measure(drawn: SVGSVGElement): Measures {
  const shapes = [...drawn.querySelectorAll<SVGGeometryElement>("path, circle, ellipse, rect, line")].filter((shape) => !shape.closest("mask"));
  const boxes = shapes.map((shape) => {
    const { stroke, strokeWidth } = getComputedStyle(shape);
    const line = stroke === "none" ? 0 : parseFloat(strokeWidth);
    const { x, y, width, height } = shape.getBBox();
    return { line, left: x - line / 2, top: y - line / 2, right: x + width + line / 2, bottom: y + height + line / 2 };
  });
  const [x, y] = [Math.min(...boxes.map((b) => b.left)), Math.min(...boxes.map((b) => b.top))];
  return {
    box: { x, y, width: Math.max(...boxes.map((b) => b.right)) - x, height: Math.max(...boxes.map((b) => b.bottom)) - y },
    line: boxes.some((b) => b.line) ? parseFloat(getComputedStyle(drawn).strokeWidth) : undefined,
  };
}

/** Large, on the grid every icon is drawn on, in the box it fills. */
function Stage({ icon, filled }: { icon: IconEntry; filled: boolean }) {
  const t = useText();
  const { lang } = useDocsLang();
  const units = (n: number, digits: number) => n.toLocaleString(lang, { maximumFractionDigits: digits });
  const lines = useId();
  const stage = useRef<HTMLDivElement>(null);
  const drawn = useRef<SVGSVGElement>(null);
  const [measures, setMeasures] = useState<Measures | null>(null);
  useLayoutEffect(() => {
    const look = () => {
      if (drawn.current && stage.current?.clientWidth) setMeasures(measure(drawn.current));
    };
    look();
    // Out of sight it has no measures: they come once the window is wide enough to show it.
    const shown = new ResizeObserver(look);
    if (stage.current) shown.observe(stage.current);
    return () => shown.disconnect();
  }, [icon.name, filled]);
  return (
    <figure className="flex flex-col gap-8">
      <div ref={stage} className="relative aspect-square overflow-hidden rounded-group bg-panel text-fg shadow-ring">
        <svg aria-hidden viewBox="0 0 16 16" fill="none" className="absolute inset-0 size-full">
          <defs>
            <pattern id={lines} width="1" height="1" patternUnits="userSpaceOnUse">
              <path d="M1 0V1H0" stroke="var(--k-line-subtle)" vectorEffect="non-scaling-stroke" />
            </pattern>
          </defs>
          <path d="M0 0h16v16H0z" fill={`url(#${lines})`} />
          <path d="M8 0v16M0 8h16" stroke="var(--k-line)" vectorEffect="non-scaling-stroke" />
        </svg>
        <Icon ref={drawn} icon={drawing(icon.name)} filled={filled} className="absolute inset-0 size-full" />
        {measures && (
          <svg aria-hidden viewBox="0 0 16 16" fill="none" className="absolute inset-0 size-full">
            <rect {...measures.box} stroke="var(--k-info)" strokeDasharray="3 3" vectorEffect="non-scaling-stroke" />
          </svg>
        )}
      </div>
      <figcaption className="flex min-h-16 justify-between gap-8 text-caption text-fg-secondary tabular">
        {measures && (
          <>
            <span>{t("{size} of 16 × 16").replace("{size}", () => `${units(measures.box.width, 1)} × ${units(measures.box.height, 1)}`)}</span>
            {measures.line && <span>{t("Line {width}").replace("{width}", () => units(measures.line ?? 0, 2))}</span>}
          </>
        )}
      </figcaption>
    </figure>
  );
}

function Take({ label, text, shown = text }: { label: string; text: string; shown?: string }) {
  const t = useText();
  const { copied, copy } = useCopy();
  const [refused, setRefused] = useState(false);
  const code = useRef<HTMLElement>(null);
  const [last, setLast] = useState(text);
  if (last !== text) {
    setLast(text);
    setRefused(false);
  }
  const take = async () => {
    const taken = await copy(text);
    setRefused(!taken);
    if (!taken && code.current) getSelection()?.selectAllChildren(code.current);
  };
  const [idle, done] = [t("Copy"), t("Copied")];
  return (
    <div>
      <div className={cn("flex items-center gap-12 ps-16 pe-6", refused ? "py-8" : "h-44")}>
        <span className="flex min-w-0 flex-1 flex-col">
          <span className="text-caption text-fg-secondary">{label}</span>
          <code ref={code} className={cn("text-small text-fg mono", refused ? "overflow-x-auto whitespace-pre" : "truncate")}>
            {refused ? text : shown}
          </code>
        </span>
        <Button size="sm" variant="ghost" aria-label={copied ? undefined : `${idle}: ${label}`} reserveLabels={[idle, done]} onClick={() => void take()}>
          {copied ? done : idle}
        </Button>
      </div>
      <p role="status" className={cn("px-16 pb-8 text-small text-danger-text text-pretty", !refused && "sr-only")}>
        {refused ? t("The browser refused to copy. The text is selected: copy it from there.") : copied ? done : ""}
      </p>
    </div>
  );
}

/** The drawing as a file of its own, in the color of the text around it. */
function standalone(drawn: SVGSVGElement, name: string): string {
  const copy = drawn.cloneNode(true) as SVGSVGElement;
  for (const name of ["class", "aria-hidden", "focusable", "style"]) copy.removeAttribute(name);
  const mask = copy.querySelector("mask");
  if (mask) {
    // Named after the icon: two in one page would otherwise cut each other.
    mask.id = `cut-${name}`;
    copy.querySelector("[mask]")?.setAttribute("mask", `url(#${mask.id})`);
  }
  return copy.outerHTML.includes("xmlns=") ? copy.outerHTML : copy.outerHTML.replace("<svg", FILE);
}
