import { memo, useEffect, useMemo, useRef, useState } from "react";
import { Button, Input, Select, icons, toast, useCopy } from "@logicplanes/kaeso-ui";
import type { Locale, Translate } from "./text";
import type { LogLine, LogShell } from "./types";

const KEPT = 10_000;
// Old lines go many at once, since each time the rest moves.
const OVER = 1_000;
const BLOCK = 100;
const SERVICES = ["gateway", "console", "caddy", "postgres", "clickhouse", "valkey"];
const ALL = "all";

// `line` is what the service wrote, `text` how it reads best.
type Line = LogLine & { id: number; time: string; text: string; level: "WARN" | "ERROR" | undefined };

const STAMP = /^(\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2})\S*Z /;
const LEVEL = /^(WARN|ERROR)\b/;
// What a program writes to color a terminal or clear its line.
const CONTROLS = new RegExp(`${String.fromCharCode(27)}\\[[0-9;?]*[ -/]*[@-~]`, "g");
// The moment stands before the line already, and the rest names the code that wrote it.
const LEFT_OUT = new Set(["timestamp", "ts", "level", "message", "msg", "fields", "target", "logger"]);

const quoted = (value: unknown) => (typeof value === "string" && /^\S+$/.test(value) ? value : JSON.stringify(value));

// Kaeso's own services and Caddy write JSON, which a person reads best as the message and what belongs to it.
function told(line: string): string {
  if (!line.startsWith("{")) return line;
  try {
    const all = JSON.parse(line) as Record<string, unknown>;
    const every = { ...all, ...(all.fields as Record<string, unknown> | undefined) };
    const message = every.message ?? every.msg;
    if (typeof message !== "string") return line;
    const level = typeof every.level === "string" ? every.level.toUpperCase() : "INFO";
    const rest = Object.entries(every).filter(([name, value]) => !LEFT_OUT.has(name) && value !== null);
    return [...(level === "INFO" ? [] : [level]), message, ...rest.map(([name, value]) => `${name}=${quoted(value)}`)].join("  ");
  } catch {
    return line;
  }
}

// Docker puts the moment, in UTC, before every line.
function read({ service, line: raw }: LogLine, id: number): Line {
  const whole = raw.replaceAll(CONTROLS, "");
  const at = STAMP.exec(whole);
  const line = at ? whole.slice(at[0].length) : whole;
  const text = told(line);
  const time = at ? new Date(`${at[1]}Z`).toLocaleTimeString("en-GB") : "";
  return { service, line, id, time, text, level: LEVEL.exec(text.trimStart())?.[1] as Line["level"] };
}

// Whole blocks of lines stay as they are while new ones come, and the browser lays out only the blocks in view.
const Block = memo(function Block({ lines, single }: { lines: Line[]; single: boolean }) {
  return (
    <div className="log-block">
      {lines.map((line) => (
        <div key={line.id} className="flex gap-16 px-20 py-1">
          {line.time !== "" && <span className="shrink-0 text-fg-secondary">{line.time}</span>}
          {!single && <span className="w-80 shrink-0 truncate text-fg-secondary">{line.service ?? ""}</span>}
          <span className="min-w-0 flex-1 whitespace-pre-wrap wrap-anywhere">
            {line.level ? (
              <>
                <span className={line.level === "ERROR" ? "font-semibold text-danger-text" : "font-semibold text-warning-text"}>{line.level}</span>
                {line.text.trimStart().slice(line.level.length)}
              </>
            ) : (
              line.text
            )}
          </span>
        </div>
      ))}
    </div>
  );
});

function blocksOf(lines: Line[]): Line[][] {
  const blocks: Line[][] = [];
  for (const line of lines) {
    const at = Math.floor(line.id / BLOCK);
    const last = blocks.at(-1);
    if (last?.[0] && Math.floor(last[0].id / BLOCK) === at) last.push(line);
    else blocks.push([line]);
  }
  return blocks;
}

const asText = (lines: Line[], single: boolean) =>
  lines.map((line) => [line.time, ...(single ? [] : [line.service ?? ""]), line.line].filter((part) => part !== "").join("\t")).join("\n") + "\n";

export function Logs({ t, locale, shell }: { t: Translate; locale: Locale; shell: LogShell }) {
  const [service, setService] = useState(ALL);
  const [lines, setLines] = useState<Line[]>([]);
  const [ended, setEnded] = useState(false);
  const [query, setQuery] = useState("");
  const [follows, setFollows] = useState(true);
  const [again, setAgain] = useState(0);
  const runs = useRef(0);
  const next = useRef(0);
  const pane = useRef<HTMLDivElement>(null);
  const { copied, copy } = useCopy();

  useEffect(() => {
    let left = false;
    next.current = 0;
    setLines([]);
    setEnded(false);
    const own = ++runs.current;
    const stop = shell.onLines((run, more) => {
      if (run !== own) return;
      const numbered = more.map((line) => read(line, next.current++));
      setLines((before) => {
        const all = [...before, ...numbered];
        return all.length > KEPT + OVER ? all.slice(-KEPT) : all;
      });
    });
    void shell
      .follow(service === ALL ? null : service, own)
      .catch(() => undefined)
      .then(() => {
        if (!left) setEnded(true);
      });
    return () => {
      left = true;
      stop();
    };
  }, [shell, service, again]);

  useEffect(() => {
    if (lines.length > 0) void shell.read();
  }, [shell, lines]);

  // An install that was stopped ended its log; whoever asks for it once more gets what it says now.
  useEffect(() => shell.onShown(() => ended && setAgain((before) => before + 1)), [shell, ended]);

  const needle = query.trim().toLowerCase();
  const shown = useMemo(
    () => (needle === "" ? lines : lines.filter((line) => line.text.toLowerCase().includes(needle) || line.line.toLowerCase().includes(needle))),
    [lines, needle],
  );
  const blocks = useMemo(() => blocksOf(shown), [shown]);
  const single = service !== ALL;

  useEffect(() => {
    if (follows && pane.current) pane.current.scrollTop = pane.current.scrollHeight;
  }, [blocks, follows]);

  const count = new Intl.NumberFormat(locale).format(shown.length);
  const counted = ended ? t("log.ended", { count }) : shown.length === 1 ? t("log.line") : t("log.lines", { count });

  return (
    <main className="flex h-dvh flex-col bg-panel text-fg">
      <div className="flex flex-wrap items-center gap-8 px-20 py-12 hairline-b">
        <Select
          size="sm"
          aria-label={t("log.service")}
          value={service}
          onValueChange={(value: string) => setService(value)}
          options={[{ value: ALL, label: t("log.all") }, ...SERVICES.map((name) => ({ value: name, label: name }))]}
        />
        <div className="min-w-140 flex-1">
          <Input
            size="sm"
            type="search"
            aria-label={t("log.search")}
            placeholder={t("log.search")}
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            onClear={() => setQuery("")}
          />
        </div>
        <span role="status" className="text-small whitespace-nowrap text-fg-secondary tabular">
          {counted}
        </span>
        <Button
          size="sm"
          variant="ghost"
          icon={copied ? icons.check : icons.copy}
          aria-label={t("log.copy")}
          disabled={shown.length === 0}
          onClick={() => void copy(asText(shown, single))}
        />
        <Button
          size="sm"
          variant="ghost"
          icon={icons.download}
          aria-label={t("log.save")}
          disabled={shown.length === 0}
          onClick={() => void shell.save(asText(shown, single)).catch(() => toast.error(t("log.saveFailed")))}
        />
      </div>
      <div className="relative min-h-0 flex-1">
        <div
          ref={pane}
          role="log"
          aria-label={t("log.text")}
          // New lines come faster than anybody could hear them.
          aria-live="off"
          tabIndex={0}
          className="h-full overflow-y-auto py-12 font-mono text-small select-text focus-ring-inset"
          onScroll={(event) => {
            const { scrollTop, scrollHeight, clientHeight } = event.currentTarget;
            setFollows(scrollHeight - scrollTop - clientHeight < 24);
          }}
        >
          {blocks.map((block) => (
            <Block key={Math.floor((block[0]?.id ?? 0) / BLOCK)} lines={block} single={single} />
          ))}
          {shown.length === 0 && (
            <p className="px-20 font-sans text-body text-fg-secondary">
              {t(needle !== "" && lines.length > 0 ? "log.noMatch" : ended ? "log.none" : "log.waiting")}
            </p>
          )}
        </div>
        {!follows && shown.length > 0 && (
          <div className="absolute inset-x-0 bottom-16 flex justify-center">
            <Button size="sm" leadingIcon={icons.chevronDown} onClick={() => setFollows(true)}>
              {t("log.latest")}
            </Button>
          </div>
        )}
      </div>
    </main>
  );
}
