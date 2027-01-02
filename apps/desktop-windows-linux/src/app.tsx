import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ThemeProvider, Toaster, TooltipProvider } from "@logicplanes/kaeso-ui";
import { LocaleProvider, type UiMessages } from "@logicplanes/kaeso-ui/i18n";
import { installOf, runs } from "./local";
import { Connecting, ProblemScreen } from "./problem";
import { Selector, Welcome, problemText } from "./selector";
import { Server, SetUp, type Begun } from "./set-up";
import { Ready, Stopped } from "./stopped";
import { localeOf, translator } from "./text";
import type { Local, Shell, Snapshot } from "./types";
import { Working, type Page } from "./work";

type Place =
  | { kind: "list"; deleting?: string }
  | { kind: "connect" }
  | { kind: "set-up"; begun?: Begun; stopped?: boolean }
  | { kind: "server" }
  | { kind: "work"; name: string };

const LIST: Place = { kind: "list" };

// The page of finished work stays for the moment the app takes to open what comes next.
const STAYS = 800;

const finished = (before: Local, now: Local) => Object.entries(before.work).some(([name, work]) => work.phase === "working" && now.work[name] === undefined);

export function App({ shell, first, local: known, messages }: { shell: Shell; first: Snapshot; local: Local; messages?: UiMessages | undefined }) {
  const [snapshot, setSnapshot] = useState(first);
  const [local, setLocal] = useState(known);
  const locale = localeOf(first.locale);
  const t = useMemo(() => translator(locale, first.platform), [locale, first.platform]);

  // Both are asked for once more at the start: what changed before the page could hear it would be lost.
  useEffect(() => {
    const read = () => void shell.snapshot().then(setSnapshot);
    read();
    return shell.onChange(read);
  }, [shell]);
  const shown = useRef(known);
  useEffect(() => {
    let newest = shown.current;
    let later: ReturnType<typeof setTimeout> | undefined;
    const take = () => {
      clearTimeout(later);
      later = undefined;
      shown.current = newest;
      setLocal(newest);
    };
    const read = async () => {
      newest = await shell.localState();
      if (finished(shown.current, newest)) later ??= setTimeout(take, STAYS);
      else take();
    };
    const stop = shell.onLocal(() => void read());
    void read();
    void shell.localLook();
    return () => {
      clearTimeout(later);
      stop();
    };
  }, [shell]);

  return (
    <LocaleProvider locale={locale} messages={messages}>
      <ThemeProvider>
        <TooltipProvider>
          <Pages page={{ t, locale, shell, platform: first.platform }} snapshot={snapshot} local={local} />
          <Toaster />
        </TooltipProvider>
      </ThemeProvider>
    </LocaleProvider>
  );
}

function Pages({ page, snapshot, local }: { page: Page; snapshot: Snapshot; local: Local }) {
  const { t, shell } = page;
  const [place, setPlace] = useState<Place>(LIST);
  const { front, instances } = snapshot;
  const instance = "instance" in front ? instances.find((one) => one.id === front.instance) : undefined;
  const install = instance && local.available ? installOf(local, instance) : undefined;
  const toList = useCallback(() => setPlace(LIST), []);

  // Whoever comes back from an instance wants the others, not the page that was left for it; unless the menu said where to.
  const before = useRef(front.kind);
  const sent = useRef(false);
  useEffect(
    () =>
      shell.onGo((asked) => {
        sent.current = before.current === "page";
        setPlace(asked.place === "set-up" ? { kind: "set-up" } : asked.place === "delete" ? { kind: "list", deleting: asked.name } : LIST);
      }),
    [shell],
  );
  useEffect(() => {
    if (front.kind === "selector" && before.current === "page" && !sent.current) setPlace(LIST);
    if (front.kind !== "page") sent.current = false;
    before.current = front.kind;
  }, [front.kind]);

  // The app opens the console of finished work only for somebody who watched it.
  const watched = place.kind === "work" && front.kind === "selector" ? place.name : null;
  useEffect(() => void shell.localWatch(watched), [shell, watched]);

  // Work that is over leaves its page: to the console, which the app opens, or back to where it was cancelled.
  const cancelled = useRef<Begun>(undefined);
  const seen = useRef<string>(undefined);
  const present = place.kind === "work" && local.work[place.name] !== undefined;
  useEffect(() => {
    if (place.kind !== "work") return;
    if (present) {
      seen.current = place.name;
      return;
    }
    if (seen.current !== place.name) return;
    seen.current = undefined;
    const begun = cancelled.current;
    cancelled.current = undefined;
    setPlace(begun?.name === place.name ? { kind: "set-up", begun, stopped: true } : LIST);
  }, [place, present]);

  const working = (name: string, title: string, leave: () => void) => {
    const work = local.work[name];
    if (!work) return null;
    return (
      <Working
        key={`${name}:${work.action}`}
        {...page}
        name={name}
        title={title}
        work={work}
        local={local}
        onCancel={() => {
          if (work.action === "set-up") cancelled.current = { name, port: work.port, servers: work.local_servers };
          void shell.localCancel(name);
        }}
        onPort={() => setPlace({ kind: "set-up", begun: { name, port: null, servers: work.local_servers } })}
        onLeave={leave}
        onDelete={() => {
          void shell.localDismiss(name);
          setPlace({ kind: "list", deleting: name });
          if (front.kind !== "selector") void shell.showSelector();
        }}
        onList={
          instances.length > 0
            ? () => {
                toList();
                if (front.kind !== "selector") void shell.showSelector();
              }
            : undefined
        }
      />
    );
  };

  if (front.kind === "connecting" && instance) {
    if (snapshot.ready) return <Ready t={t} />;
    return (
      (install && working(install.name, instance.name, () => void shell.retryInstance(instance.id, false))) ?? (
        <Connecting t={t} shell={shell} instance={instance} />
      )
    );
  }
  if (front.kind === "problem" && instance) {
    const work = install && working(install.name, instance.name, () => void shell.retryInstance(instance.id, false));
    if (work) return work;
    if (install && !runs(install)) return <Stopped {...page} instance={instance} install={install} local={local} />;
    return <ProblemScreen key={`${instance.id}:${front.problem.kind}`} t={t} shell={shell} instance={instance} problem={front.problem} />;
  }

  const setUp = () => setPlace({ kind: "set-up" });
  const toWork = (name: string) => setPlace({ kind: "work", name });
  const selection = { t, shell, snapshot, local, onSetUp: setUp, onWork: toWork };
  switch (place.kind) {
    case "set-up":
      return (
        <SetUp
          key={place.begun?.name ?? "new"}
          {...page}
          local={local}
          begun={place.begun}
          stopped={place.stopped ?? false}
          onStart={toWork}
          onServer={() => setPlace({ kind: "server" })}
          onLeave={toList}
        />
      );
    case "server":
      return (
        <Server
          {...page}
          onLocal={setUp}
          onConnect={async (address) => {
            const check = await shell.checkAddress(address);
            if (check.status === "known") await shell.openInstance(check.id);
            else if (check.status === "kaeso") await shell.addInstance(check.url);
            else return t(check.status === "problem" ? problemText(check.problem) : "address.empty");
            toList();
            return undefined;
          }}
        />
      );
    case "work": {
      const known = local.installs.find((one) => one.name === place.name)?.instance;
      const title = instances.find((one) => one.id === known)?.name ?? place.name;
      const work = working(place.name, title, toList);
      if (work) return work;
      break;
    }
    default:
  }
  if (instances.length === 0 && local.available && place.kind !== "connect") return <Welcome {...selection} onConnect={() => setPlace({ kind: "connect" })} />;
  return (
    <Selector {...selection} deleting={place.kind === "list" ? place.deleting : undefined} onDeleted={toList} onBack={local.available ? toList : undefined} />
  );
}
