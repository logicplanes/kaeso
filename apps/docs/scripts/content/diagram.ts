import { createHash } from "node:crypto";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { font, neutral, radius } from "@logicplanes/kaeso-tokens";

export const DIAGRAM_THEMES = ["light", "dark"] as const;
export type DiagramTheme = (typeof DIAGRAM_THEMES)[number];

export const DIAGRAM_LANG = "mermaid";
export const DIAGRAM_ROLES: readonly string[] = ["accent", "outside"];
export const DIAGRAM_COMMAND = "pnpm --filter kaeso-docs diagrams";
const REVISION = 9;

export interface DiagramText {
  title?: string;
  description?: string;
}

export interface DiagramJob {
  key: string;
  code: string;
  file: string;
  line: number;
}

const ENTITIES: Record<string, string> = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", nbsp: " " };

const decode = (s: string) =>
  s.replace(/&(#\d+|#x[\da-f]+|\w+);/gi, (whole, name: string) => {
    if (name[0] !== "#") return ENTITIES[name.toLowerCase()] ?? whole;
    return String.fromCodePoint(name[1] === "x" || name[1] === "X" ? parseInt(name.slice(2), 16) : Number(name.slice(1)));
  });

export function diagramText(code: string): DiagramText {
  const title = /^[ \t]*accTitle[ \t]*:[ \t]*(.+?)[ \t]*$/m.exec(code)?.[1];
  const block = /^[ \t]*accDescr[ \t]*\{([\s\S]*?)\}/m.exec(code)?.[1];
  const line = /^[ \t]*accDescr[ \t]*:[ \t]*(.+?)[ \t]*$/m.exec(code)?.[1];
  const description = (block ?? line ?? "")
    .split("\n")
    .map((l) => l.trim())
    .filter(Boolean)
    .join(" ");
  return { ...(title ? { title } : {}), ...(description ? { description } : {}) };
}

export function mermaidVersion(docsRoot: string): string {
  const pkg = join(docsRoot, "node_modules", "mermaid", "package.json");
  return existsSync(pkg) ? (JSON.parse(readFileSync(pkg, "utf8")) as { version: string }).version : "unknown";
}

export const DIAGRAM_RADIUS = Number.parseInt(radius.well, 10);
const SIZE = 14;
const SMALL = 12;
const FLOWCHART = /^\s*(?:---[ \t]*\r?\n[\s\S]*?\r?\n---[ \t]*\r?\n\s*)?(?:flowchart|graph)\b/;

const inks = (theme: DiagramTheme) => {
  const c = (name: keyof typeof neutral) => neutral[name][theme];
  return {
    text: c("text"),
    secondary: c("text-secondary"),
    ground: c("fill-1"),
    raised: c("bg-raised"),
    ring: c("line-strong"),
    edge: c("line-field"),
    ink: c("ink"),
    onInk: c("on-ink"),
  };
};

// As Mermaid's own statements, not as styles afterwards: it sizes a label's box by the size it knows.
export function styledCode(code: string, theme: DiagramTheme): string {
  if (!FLOWCHART.test(code)) return code;
  const { secondary, ground, ring, ink, onInk } = inks(theme);
  return [
    code.trimEnd(),
    `classDef accent fill:${ink},stroke:${ink},color:${onInk}`,
    `classDef outside fill:${ground},stroke:${ring},color:${secondary},stroke-dasharray:4 3`,
    `linkStyle default color:${secondary},font-size:${SMALL}px`,
  ].join("\n");
}

// For the page the diagrams are drawn in: Mermaid takes no style sheet, but keeps these class names for one.
export function diagramCss(theme: DiagramTheme): string {
  const { secondary, ground, ring, ink, onInk } = inks(theme);
  return [
    `.edgeLabel text{fill:${secondary};font-size:${SMALL}px;}`,
    `.edgeLabel rect{fill:${ground};stroke:none;}`,
    `.cluster rect{fill:none;stroke:${ring};stroke-dasharray:4 4;}`,
    `.cluster-label{fill:${secondary};font-size:${SMALL}px;}`,
    `.state-start,.end-state-inner,.fork-join{fill:${ink};stroke:${ink};}`,
    `.state-end{stroke:${ink};}`,
    `.sequenceNumberCircle{fill:${ink};}`,
    `.sequenceNumber{fill:${onInk};font-size:11px;font-weight:600;}`,
  ].join("");
}

// A diagram is measured with Inter itself, so it doesn't name the fonts a page is drawn in until Inter arrives.
export const DIAGRAM_FONT = font.sans.replace(/"Inter Fallback[^"]*", /g, "");

export function mermaidConfig(theme: DiagramTheme): Record<string, unknown> {
  const { text, secondary, ground, raised, ring, edge, onInk } = inks(theme);
  return {
    startOnLoad: false,
    securityLevel: "strict",
    theme: "base",
    layout: "layered",
    darkMode: theme === "dark",
    fontFamily: DIAGRAM_FONT,
    fontSize: SIZE,
    markdownAutoWrap: false,
    flowchart: {
      useMaxWidth: false,
      wrappingWidth: 240,
      minNodeWidth: 0,
      curve: "rounded",
      padding: 16,
      nodeSpacing: 40,
      rankSpacing: 48,
      diagramPadding: 4,
    },
    sequence: {
      useMaxWidth: false,
      mirrorActors: false,
      diagramMarginX: 4,
      diagramMarginY: 12,
      actorMargin: 40,
      width: 120,
      height: 44,
      boxMargin: 8,
      boxTextMargin: 6,
      noteMargin: 10,
      actorFontFamily: DIAGRAM_FONT,
      noteFontFamily: DIAGRAM_FONT,
      messageFontFamily: DIAGRAM_FONT,
      actorFontSize: SIZE,
      actorFontWeight: 600,
      noteFontSize: 13,
      messageFontSize: SIZE,
      wrap: false,
    },
    state: { useMaxWidth: false, minNodeWidth: 0 },
    themeVariables: {
      darkMode: theme === "dark",
      background: ground,
      fontFamily: DIAGRAM_FONT,
      fontSize: `${SIZE}px`,
      radius: DIAGRAM_RADIUS,
      textColor: text,
      primaryColor: raised,
      primaryBorderColor: ring,
      primaryTextColor: text,
      secondaryColor: ground,
      secondaryBorderColor: ring,
      secondaryTextColor: text,
      tertiaryColor: ground,
      tertiaryBorderColor: ring,
      tertiaryTextColor: text,
      mainBkg: raised,
      nodeBorder: ring,
      nodeTextColor: text,
      lineColor: edge,
      clusterBkg: "none",
      clusterBorder: ring,
      titleColor: secondary,
      edgeLabelBackground: ground,
      actorBkg: raised,
      actorBorder: ring,
      actorTextColor: text,
      actorLineColor: ring,
      signalColor: edge,
      signalTextColor: text,
      labelBoxBkgColor: raised,
      labelBoxBorderColor: ring,
      labelTextColor: secondary,
      loopTextColor: secondary,
      noteBkgColor: raised,
      noteBorderColor: ring,
      noteTextColor: text,
      activationBkgColor: raised,
      activationBorderColor: ring,
      sequenceNumberColor: onInk,
      stateBkg: raised,
      stateLabelColor: text,
      compositeBackground: ground,
      compositeTitleBackground: ground,
      altBackground: ground,
      transitionColor: edge,
      transitionLabelColor: secondary,
      errorBkgColor: ground,
      errorTextColor: text,
    },
  };
}

export function diagramKey(code: string, version: string): string {
  const looks = DIAGRAM_THEMES.map((t) => [mermaidConfig(t), styledCode("flowchart", t), diagramCss(t)]);
  return createHash("sha256")
    .update(JSON.stringify([REVISION, version, DIAGRAM_RADIUS, looks, code.replace(/\r\n?/g, "\n").trim()]))
    .digest("hex")
    .slice(0, 16);
}

export const diagramFile = (key: string, theme: DiagramTheme) => `${key}.${theme}.svg`;

export function diagramFiles(dir: string): string[] {
  return existsSync(dir)
    ? readdirSync(dir)
        .filter((f) => f.endsWith(".svg"))
        .sort()
    : [];
}

export function svgLabels(svg: string): string[] {
  return [...svg.matchAll(/<text\b[^>]*>([\s\S]*?)<\/text>/g)]
    .map((m) =>
      decode((m[1] ?? "").replace(/<[^>]*>/g, " "))
        .replace(/\s+/g, " ")
        .trim(),
    )
    .filter(Boolean);
}

export function svgFocus(svg: string): number | undefined {
  const root = /<svg\b[^>]*>/.exec(svg)?.[0] ?? "";
  const focus = Number(/\sdata-focus="([\d.]+)"/.exec(root)?.[1]);
  return focus >= 0 && focus <= 1 ? focus : undefined;
}

export function svgSize(svg: string): { width: number; height: number } | null {
  const root = /<svg\b[^>]*>/.exec(svg)?.[0] ?? "";
  const width = Number(/\swidth="([\d.]+)"/.exec(root)?.[1]);
  const height = Number(/\sheight="([\d.]+)"/.exec(root)?.[1]);
  return width > 0 && height > 0 ? { width, height } : null;
}
