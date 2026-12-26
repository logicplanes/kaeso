import type { JavaScriptScanner } from "shiki/engine/javascript";
import type { CodeLang, CodeToken, Highlighted } from "./highlighter.js";
import { kaesoShikiTheme } from "./kaeso-theme.js";
import { codeToneClass, codeTokenClass } from "./tones.js";

type Grammar = { name: string };
type GrammarState = object;
type Highlighter = {
  codeToTokens: (
    code: string,
    o: { lang: string; theme: string; tokenizeMaxLineLength?: number | undefined; grammarState?: GrammarState | undefined },
  ) => { tokens: { content: string; color?: string | undefined; fontStyle?: number | undefined }[][]; grammarState?: GrammarState | undefined };
  loadLanguage: (...l: unknown[]) => Promise<void>;
  getLanguage: (name: string) => object;
};
type CreateEngine = typeof import("shiki/engine/javascript").createJavaScriptRegexEngine;
let instance: Promise<Highlighter> | null = null;
let ready: Highlighter | null = null;

const HIGHLIGHT_MAX_LINE = 2_000;

const SLICE_MS = 8;
const FRAME_MS = 12;

const PAUSED = new Error("paused");
let pauseAt = Infinity;
const pauseWhenDue = () => {
  if (performance.now() > pauseAt) throw PAUSED;
};

// A pattern costs most the first time code meets it, when it is translated and then compiled: for a large grammar's first line that is
// hundreds of milliseconds together. So each is readied by itself, and once the time is up the line is left; it starts again later and
// finds what was readied.
function pausingEngine(create: CreateEngine) {
  const patterns = new Map<string, RegExp | Error>();
  const readied = new WeakSet<RegExp>();
  const engine = create({ cache: patterns });
  return {
    ...engine,
    createScanner(sources: (string | RegExp)[]) {
      for (const source of sources) {
        if (typeof source !== "string" || patterns.has(source)) continue;
        engine.createScanner([source]);
        pauseWhenDue();
      }
      const scanner = engine.createScanner(sources) as JavaScriptScanner;
      let fresh = scanner.regexps;
      return {
        findNextMatchSync(...search: Parameters<JavaScriptScanner["findNextMatchSync"]>) {
          for (const regexp of fresh) {
            if (!regexp || readied.has(regexp)) continue;
            regexp.lastIndex = search[1];
            regexp.exec(typeof search[0] === "string" ? search[0] : search[0].content);
            readied.add(regexp);
            pauseWhenDue();
          }
          fresh = [];
          return scanner.findNextMatchSync(...search);
        },
      };
    },
  };
}

export function getHighlighter(): Promise<Highlighter> {
  instance ??= (async () => {
    const [{ createHighlighterCore }, { createJavaScriptRegexEngine }] = await Promise.all([import("shiki/core"), import("shiki/engine/javascript")]);
    ready = (await createHighlighterCore({
      themes: [kaesoShikiTheme as never],
      langs: [],
      engine: pausingEngine(createJavaScriptRegexEngine),
    })) as unknown as Highlighter;
    return ready;
  })().catch((error: unknown) => {
    instance = null;
    throw error;
  });
  return instance;
}

type Loader = () => Promise<{ default: Grammar[] }>;
const LOADERS: Record<Exclude<CodeLang, "text">, Loader> = {
  ts: () => import("shiki/dist/langs/typescript.mjs"),
  tsx: () => import("shiki/dist/langs/tsx.mjs"),
  js: () => import("shiki/dist/langs/javascript.mjs"),
  jsx: () => import("shiki/dist/langs/jsx.mjs"),
  json: () => import("shiki/dist/langs/json.mjs"),
  jsonc: () => import("shiki/dist/langs/jsonc.mjs"),
  bash: () => import("shiki/dist/langs/bash.mjs"),
  shellsession: () => import("shiki/dist/langs/bash.mjs"),
  powershell: () => import("shiki/dist/langs/powershell.mjs"),
  python: () => import("shiki/dist/langs/python.mjs"),
  yaml: () => import("shiki/dist/langs/yaml.mjs"),
  toml: () => import("shiki/dist/langs/toml.mjs"),
  ini: () => import("shiki/dist/langs/ini.mjs"),
  dotenv: () => import("shiki/dist/langs/dotenv.mjs"),
  diff: () => import("shiki/dist/langs/diff.mjs"),
  rust: () => import("shiki/dist/langs/rust.mjs"),
  go: () => import("shiki/dist/langs/go.mjs"),
  sql: () => import("shiki/dist/langs/sql.mjs"),
  html: () => import("shiki/dist/langs/html.mjs"),
  css: () => import("shiki/dist/langs/css.mjs"),
  scss: () => import("shiki/dist/langs/scss.mjs"),
  xml: () => import("shiki/dist/langs/xml.mjs"),
  markdown: () => import("shiki/dist/langs/markdown.mjs"),
  dockerfile: () => import("shiki/dist/langs/dockerfile.mjs"),
  http: () => import("shiki/dist/langs/http.mjs"),
  graphql: () => import("shiki/dist/langs/graphql.mjs"),
  java: () => import("shiki/dist/langs/java.mjs"),
  kotlin: () => import("shiki/dist/langs/kotlin.mjs"),
  swift: () => import("shiki/dist/langs/swift.mjs"),
  c: () => import("shiki/dist/langs/c.mjs"),
  cpp: () => import("shiki/dist/langs/cpp.mjs"),
  csharp: () => import("shiki/dist/langs/csharp.mjs"),
  php: () => import("shiki/dist/langs/php.mjs"),
  ruby: () => import("shiki/dist/langs/ruby.mjs"),
  lua: () => import("shiki/dist/langs/lua.mjs"),
  hcl: () => import("shiki/dist/langs/hcl.mjs"),
  nginx: () => import("shiki/dist/langs/nginx.mjs"),
  make: () => import("shiki/dist/langs/make.mjs"),
  proto: () => import("shiki/dist/langs/proto.mjs"),
  vue: () => import("shiki/dist/langs/vue.mjs"),
  svelte: () => import("shiki/dist/langs/svelte.mjs"),
};

const grammars: Partial<Record<CodeLang, Promise<string>>> = {};
const loaded: Partial<Record<CodeLang, string>> = {};

function grammar(lang: Exclude<CodeLang, "text">): Promise<string> {
  let pending = grammars[lang];
  if (!pending) {
    // The grammar's chunk is asked for together with the highlighter's, not after it. A language module lists the grammars it embeds first and its own grammar last.
    pending = Promise.all([getHighlighter(), LOADERS[lang]()]).then(async ([h, { default: list }]) => {
      await h.loadLanguage(list);
      return (loaded[lang] = list[list.length - 1]?.name ?? lang);
    });
    pending.catch(() => delete grammars[lang]);
    grammars[lang] = pending;
  }
  return pending;
}

const PROMPT = /^(?:\(\S+\)\s*)?(?:[\w.-]+@[\w.-]+(?::\S*)?|~\S*)?[$#%❯➜] /;

const paint = (h: Highlighter, line: string, lang: string, grammarState: GrammarState | undefined) =>
  h.codeToTokens(line, { lang, theme: "kaeso", tokenizeMaxLineLength: HIGHLIGHT_MAX_LINE, grammarState });

/** Highlights `code` a line at a time. `advance` goes on until the time is up and says whether it reached the end. */
function painter(h: Highlighter, code: string, lang: string) {
  const source = code.split("\n");
  const lines: CodeToken[][] = [];
  let state: GrammarState | undefined;
  let built = h.getLanguage(lang);
  return {
    lines,
    advance(until: number, betweenLines: boolean): boolean {
      // Shiki builds a grammar anew when a language it can embed loads, as YAML in Markdown. A state from before means nothing to the new one.
      const now = h.getLanguage(lang);
      if (now !== built) {
        built = now;
        state = undefined;
        lines.length = 0;
      }
      pauseAt = until;
      try {
        while (lines.length < source.length) {
          const { tokens: painted, grammarState } = paint(h, source[lines.length] ?? "", lang, state);
          state = grammarState;
          lines.push((painted[0] ?? []).map((token) => ({ content: token.content, className: codeTokenClass(token.color, token.fontStyle) })));
          if (betweenLines && performance.now() > until) break;
        }
      } catch (error) {
        if (error !== PAUSED) throw error;
      } finally {
        pauseAt = Infinity;
      }
      return lines.length === source.length;
    },
  };
}

interface Session {
  commands: string;
  dress: (commands: readonly CodeToken[][]) => CodeToken[][];
}

// Shiki's shellsession grammar colours only the prompt, so a session highlights each command with the shell grammar and leaves its output plain.
// A session without a single prompt is a list of commands, as in a `console` fence of a model's reply.
function session(code: string): Session | null {
  let continued = false;
  const lines = code.split("\n").map((line) => {
    const prompt = continued ? "" : PROMPT.exec(line)?.[0];
    continued = prompt !== undefined && line.endsWith("\\");
    return { line, prompt };
  });
  if (lines.every(({ prompt }) => prompt === undefined)) return null;
  return {
    commands: lines.map(({ line, prompt }) => (prompt === undefined ? "" : line.slice(prompt.length))).join("\n"),
    dress: (commands) =>
      lines.slice(0, commands.length).map(({ line, prompt }, i) => {
        if (prompt === undefined) return line ? [{ content: line, className: "" }] : [];
        return [...(prompt ? [{ content: prompt, className: codeToneClass("punctuation") }] : []), ...(commands[i] ?? [])];
      }),
  };
}

function start(h: Highlighter, code: string, lang: Exclude<CodeLang, "text">, id: string) {
  const parts = lang === "shellsession" ? session(code) : null;
  const work = painter(h, parts?.commands ?? code, id);
  return { advance: work.advance, tokens: () => parts?.dress(work.lines) ?? work.lines };
}

const nextTask = () => new Promise<void>((resolve) => setTimeout(resolve));

/** The tokens, worked out in short tasks, so the page answers in between. A single pattern can't be split: the largest take tens of milliseconds. */
export async function tokens(code: string, lang: Exclude<CodeLang, "text">): Promise<CodeToken[][]> {
  const id = await grammar(lang);
  const work = start(await getHighlighter(), code, lang, id);
  while (!work.advance(performance.now() + SLICE_MS, true)) await nextTask();
  return work.tokens();
}

/**
 * The tokens at once when the language has loaded, so code that changes or appears later is drawn in colour on its first frame. Patterns no
 * code has met yet get no more than a frame's time: the lines from there on are left out, for `tokens` to finish.
 */
export function tokensNow(code: string, lang: Exclude<CodeLang, "text">): Highlighted | undefined {
  const id = loaded[lang];
  if (!ready || id === undefined) return undefined;
  const work = start(ready, code, lang, id);
  const whole = work.advance(performance.now() + FRAME_MS, false);
  return { tokens: work.tokens(), whole };
}
