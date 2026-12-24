import { afterAll, beforeAll, describe, expect, it } from "vitest";
import type { Browser } from "@playwright/test";
import { neutral } from "@logicplanes/kaeso-tokens";
import { svgFocus, svgLabels, svgSize } from "./diagram.ts";
import { interFonts, launchRenderer, renderMermaid } from "./mermaid.ts";
import { renderInPage } from "./mermaid-page.ts";

let browser: Browser;
beforeAll(async () => {
  browser = await launchRenderer();
}, 60_000);
afterAll(() => browser?.close());

const rgb = (hex: string) => `rgb(${[1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)).join(", ")})`;
const render = (code: string) => renderMermaid([{ key: "k1", code }], { fonts: interFonts(process.cwd()), browser });

describe("renderMermaid", () => {
  it("draws a light and a dark SVG that need nothing from the page: no stylesheet, classes, styles, scripts or links", async () => {
    const [result] = await render(
      'flowchart LR\n  accTitle: Route of a request\n  accDescr: An app calls Kaeso, which calls the provider.\n  app[App] -- /v1 --> kaeso[Kaeso]\n  kaeso --> provider[(Provider)]\n  click app "https://example.com"',
    );
    if (!result?.ok) throw new Error(JSON.stringify(result));
    for (const theme of ["light", "dark"] as const) {
      const svg = result.svg[theme];
      expect(svg).toMatch(/^<svg [^>]*role="img"/);
      expect(svg).not.toMatch(/<style|<script|<foreignObject|\sclass=|\sstyle=|\son\w+=|href="http|<!--|\sfilter=/i);
      expect(svg).toContain(">Route of a request</title>");
      expect(svg).toContain(">An app calls Kaeso, which calls the provider.</desc>");
      expect(svgLabels(svg)).toEqual(expect.arrayContaining(["App", "Kaeso", "Provider", "/v1"]));
      expect(svgSize(svg)?.width).toBeGreaterThan(200);
      expect(svg).toContain(`fill="${rgb(neutral["bg-raised"][theme])}"`);
      expect(svg).toContain(`fill="${rgb(neutral.text[theme])}"`);
      expect(svg).toMatch(/<rect [^>]*rx="4"/);
      expect(svg).toContain("Inter Variable");
    }
    expect(svgSize(result.svg.light)).toEqual(svgSize(result.svg.dark));
    expect(svgFocus(result.svg.light)).toBeUndefined();
  }, 60_000);

  it("records where Kaeso's part sits across the drawing, so a diagram wider than a phone opens on it", async () => {
    const [result] = await render(
      "flowchart LR\n  accTitle: Left to right\n  app[App] --> gateway[Gateway]:::accent --> one[One] --> two[Two] --> three[Three]",
    );
    if (!result?.ok) throw new Error(JSON.stringify(result));
    const focus = svgFocus(result.svg.light);
    expect(focus).toBeGreaterThan(0.15);
    expect(focus).toBeLessThan(0.4);
    expect(svgFocus(result.svg.dark)).toBe(focus);
  }, 60_000);

  it("draws Kaeso's part in ink, outside parties dashed, and a subgraph's title on top of the lines in its corner", async () => {
    const [result] = await render(
      "flowchart TD\n  accTitle: Install\n  app[App]:::outside --> gateway\n  subgraph server [Your server]\n    gateway[Gateway]:::accent --> db[(PostgreSQL)]\n  end\n  gateway -. fails .-> app",
    );
    if (!result?.ok) throw new Error(JSON.stringify(result));
    for (const theme of ["light", "dark"] as const) {
      const svg = result.svg[theme];
      expect(svg).toContain(`stroke="${rgb(neutral.ink[theme])}"`);
      expect(svg).toContain(`fill="${rgb(neutral["on-ink"][theme])}"`);
      expect(svg).toMatch(/stroke-dasharray="4(px)?,? 3(px)?"/);
      expect(svg).toMatch(/<path [^>]*stroke-dasharray="[1-9]/);
      const title = svg.indexOf(">Your server</text>");
      expect(svgLabels(svg)).toContain("Your server");
      expect(svg.slice(title - 600, title)).toContain(`fill="${rgb(neutral["fill-1"][theme])}"`);
      expect(title).toBeGreaterThan(svg.lastIndexOf("<path"));
    }
  }, 60_000);

  it("moves a subgraph's title along its top until no line runs under it", async () => {
    const [result] = await render(
      "flowchart TD\n  accTitle: Stores\n  gateway[Gateway] --> postgres[(PostgreSQL)]\n  gateway --> clickhouse[(ClickHouse)]\n  gateway --> valkey[(Valkey)]\n  subgraph internal [Internal network]\n    postgres\n    clickhouse\n    valkey\n  end",
    );
    if (!result?.ok) throw new Error(JSON.stringify(result));
    const page = await browser.newPage();
    try {
      await page.setContent(result.svg.light);
      const placed = await page.evaluate(() => {
        const svg = document.querySelector("svg") as SVGSVGElement;
        const text = [...svg.querySelectorAll("text")].find((t) => t.textContent?.includes("Internal network"));
        let label = text?.parentElement ?? null;
        while (label && !label.querySelector(":scope > rect")) label = label.parentElement;
        const mask = label?.querySelector(":scope > rect")?.getBoundingClientRect();
        if (!mask) return null;
        const frame = [...svg.querySelectorAll("rect[stroke-dasharray]")]
          .map((r) => r.getBoundingClientRect())
          .find((r) => r.left <= mask.left && r.right >= mask.right && r.top <= mask.top && r.bottom >= mask.bottom);
        const lines = [...svg.querySelectorAll("path")].filter((p) => getComputedStyle(p).fill === "none" && !p.closest("g[transform]"));
        const under = lines.flatMap((path) => {
          const m = path.getScreenCTM() ?? new DOMMatrix();
          return Array.from({ length: 50 }, (_, i) => path.getPointAtLength((path.getTotalLength() * i) / 49).matrixTransform(m)).filter(
            (q) => q.x > mask.left && q.x < mask.right && q.y > mask.top && q.y < mask.bottom,
          );
        });
        return { lines: lines.length, under: under.length, fromTop: frame ? mask.top - frame.top : null, fromLeft: frame ? mask.left - frame.left : null };
      });
      expect(placed?.lines).toBe(3);
      expect(placed?.under).toBe(0);
      expect(placed?.fromTop).toBeLessThan(12);
      expect(placed?.fromLeft).toBeGreaterThan(8);
    } finally {
      await page.close();
    }
  }, 60_000);

  it("removes every comment of mermaid's markup from the drawing, nested ones too", async () => {
    const page = await browser.newPage();
    try {
      await page.evaluate(() => {
        Object.assign(window, {
          mermaid: {
            initialize: () => undefined,
            parse: async () => true,
            render: async () => ({ svg: '<svg viewBox="0 0 40 20"><!-- a --><g><!--<!-- b --><text>Label</text><!-- c --></g><!----></svg>', warnings: [] }),
          },
        });
      });
      const [result] = await page.evaluate(renderInPage, {
        jobs: [{ key: "c1", code: "flowchart LR", styled: { light: "", dark: "" } }],
        looks: { light: { config: {}, css: "" }, dark: { config: {}, css: "" } },
        radius: 10,
      });
      if (!result?.ok) throw new Error(JSON.stringify(result));
      for (const svg of Object.values(result.svg)) {
        expect(svg).not.toContain("<!--");
        expect(svg).not.toContain("-->");
        expect(svgLabels(svg)).toEqual(["Label"]);
      }
    } finally {
      await page.close();
    }
  }, 60_000);

  it("draws sequence and state diagrams with every label as text", async () => {
    const [sequence] = await render(
      "sequenceDiagram\n  accTitle: Reply\n  participant App\n  participant Gateway\n  App->>Gateway: Request\n  Gateway-->>App: Reply",
    );
    const [state] = await render(
      "stateDiagram-v2\n  accTitle: Stream\n  [*] --> ResponseStart\n  ResponseStart --> ResponseStop: no blocks\n  ResponseStop --> [*]",
    );
    if (!sequence?.ok || !state?.ok) throw new Error("not drawn");
    expect(svgLabels(sequence.svg.light)).toEqual(expect.arrayContaining(["App", "Gateway", "Request", "Reply"]));
    expect(svgLabels(state.svg.dark)).toEqual(expect.arrayContaining(["ResponseStart", "ResponseStop", "no blocks"]));
  }, 60_000);

  it("says on which line of the diagram it stopped parsing", async () => {
    const [result] = await render("flowchart LR\n  accTitle: Broken\n  a --> b\n  b -->> \n  c");
    expect(result).toMatchObject({ key: "k1", ok: false, line: 4 });
    expect(result?.ok === false && result.message).toMatch(/^Error at line 4, column \d+: Expected a node id[^|]*$/);
    const [unknown] = await render("flowchat LR\n  a --> b");
    expect(unknown).toMatchObject({ ok: false });
    expect(unknown?.ok === false && unknown.message).toMatch(/No diagram type detected/);
  }, 60_000);

  it("draws nothing when Mermaid ignores something in the diagram, and says what", async () => {
    const [result] = await render("flowchart LR\n  accTitle: Style\n  a --> b\n  style a glow:4px");
    expect(result).toMatchObject({ key: "k1", ok: false });
    expect(result?.ok === false && result.message).toMatch(/glow/);
  }, 60_000);

  it("starts and closes a browser of its own when it isn't given one, and asks for none without diagrams", async () => {
    expect(await renderMermaid([], { fonts: [] })).toEqual([]);
    const [result] = await renderMermaid([{ key: "own", code: "flowchart LR\n  accTitle: Own\n  a --> b" }], { fonts: interFonts(process.cwd()) });
    expect(result).toMatchObject({ key: "own", ok: true });
  }, 60_000);
});
