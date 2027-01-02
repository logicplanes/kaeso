import { useEffect, useRef, useState, type ReactNode } from "react";
import { Button, CodeBlock, Icon, List, Spinner, icons } from "@logicplanes/kaeso-ui";
import { engineName, nowDoing } from "./local";
import { size } from "./sizes";
import { Quiet, Stage, type Mark } from "./stage";
import { Steps } from "./steps";
import type { Locale, TextKey, Translate } from "./text";
import type { Action, Docker, Failure, Guide, Install, Local, Shell, Snapshot, Work } from "./types";

export type Page = { t: Translate; locale: Locale; shell: Shell; platform: Snapshot["platform"] };

const HEADINGS: Record<Exclude<Action, "set-up" | "update">, TextKey> = {
  start: "work.start",
  stop: "work.stop",
  restart: "work.restart",
  "local-servers": "work.servers",
  remove: "work.remove",
};
// What an update does while the install still runs as before.
const BEFORE: ReadonlySet<string> = new Set(["docker", "release", "images"]);
const MARKS: Record<Exclude<Action, "set-up" | "update">, Mark> = {
  start: "instance",
  stop: "stop",
  restart: "refresh",
  "local-servers": "instance",
  remove: "delete",
};

export function Working({
  t,
  locale,
  shell,
  platform,
  name,
  title,
  work,
  local,
  onCancel,
  onPort,
  onLeave,
  onDelete,
  onList,
}: Page & {
  name: string;
  // What the person calls the install.
  title: string;
  work: Work;
  local: Local;
  onCancel: () => void;
  // Goes back to the set-up page to choose another port.
  onPort: () => void;
  onLeave: () => void;
  // Asks once more whether to delete.
  onDelete: () => void;
  // The work goes on while the person looks at the other instances.
  onList: (() => void) | undefined;
}) {
  const install = local.installs.find((known) => known.name === name);
  const page = { t, locale, shell, platform };
  const cancel = (
    <Button variant="quiet" disabled={work.phase === "stopping"} onClick={onCancel}>
      {t("cancel")}
    </Button>
  );

  if (work.phase === "waits-for-docker") return <DockerMissing {...page} title={title} setsUp={work.action === "set-up"} cancel={cancel} />;
  if (work.phase === "waits-for-docker-to-run") {
    const engine = local.check?.engine ?? null;
    return (
      <Stage
        alert
        mark="warning"
        title={t("fail.dockerStopped.title")}
        hint={t(engine === "docker_desktop" || platform === "windows" ? "fail.dockerStopped.desktop" : "fail.dockerStopped.engine", {
          engine: platform === "windows" ? "Docker Desktop" : engineName(engine),
        })}
      >
        <Button fullWidth variant="primary" autoFocus onClick={() => void shell.localTryNow(name)}>
          {t("problem.retry")}
        </Button>
        <Quiet>{cancel}</Quiet>
      </Stage>
    );
  }
  if (work.phase === "failed")
    return <Failed {...page} name={name} title={title} work={work} install={install} local={local} onPort={onPort} onLeave={onLeave} onDelete={onDelete} />;

  const starting = work.steps.find((step) => step.step === "docker" && step.state === "running")
    ? work.notes.find((note) => note.reason === "docker_stopped")
    : undefined;
  const asks = starting && dockerStarts(t, starting, platform);
  // It goes on all the same, and what somebody chose comes to nothing for now.
  const apart = work.notes.some((note) => note.reason === "local_servers_unreachable") ? t("work.serversApart") : undefined;
  const downloads = work.steps.some((step) => step.step === "images");
  // From there on, stopping would leave the install down.
  const ends = work.action === "update" && work.steps.some((step) => step.state !== "ahead" && !BEFORE.has(step.step));
  const others = onList && (
    <Button variant="quiet" onClick={onList}>
      {t("problem.switch")}
    </Button>
  );
  const trailing =
    work.phase === "stopping"
      ? t("local.state.stopping")
      : starting?.details.engine && starting.details.engine !== "engine"
        ? engineName(starting.details.engine)
        : undefined;

  if (work.action === "set-up" || work.action === "update" || downloads) {
    const version = install?.update;
    const heading =
      work.action === "set-up"
        ? t("work.setUp")
        : work.action === "update"
          ? version
            ? t("work.update.to", { name: title, version })
            : t("work.update", { name: title })
          : t(HEADINGS[work.action], { name: title });
    return (
      <Stage busy title={heading} hint={asks ?? apart ?? t(work.action === "update" ? "work.update.hint" : "work.goesOn")}>
        <Steps t={t} locale={locale} steps={work.steps} trailing={trailing} />
        <div className="mt-16">
          <Quiet>
            {others}
            {!ends && cancel}
          </Quiet>
        </div>
      </Stage>
    );
  }
  return (
    <Stage
      busy
      mark={MARKS[work.action]}
      title={t(HEADINGS[work.action], { name: title })}
      hint={work.phase === "stopping" ? t("local.state.stopping") : (asks ?? apart ?? t(nowDoing(work)))}
    >
      <Quiet>
        {others}
        {work.action === "start" && cancel}
      </Quiet>
    </Stage>
  );
}

function dockerStarts(t: Translate, note: Failure, platform: Snapshot["platform"]): string {
  const { engine } = note.details;
  if (engine === "docker_desktop") return t("work.dockerStarts.desktop");
  if (engine === "engine" && platform === "linux") return t("work.dockerStarts.asks");
  return t("work.dockerStarts", { engine: engineName(engine) });
}

const WAYS: Record<Snapshot["platform"], { guide: Guide; title: string; address: string }[]> = {
  windows: [{ guide: "docker-desktop", title: "Docker Desktop", address: "docs.docker.com" }],
  linux: [
    { guide: "docker", title: "Docker Engine", address: "docs.docker.com" },
    { guide: "docker-desktop", title: "Docker Desktop", address: "docs.docker.com" },
  ],
};

function DockerMissing({ t, shell, platform, title, setsUp, cancel }: Page & { title: string; setsUp: boolean; cancel: ReactNode }) {
  return (
    <Stage title={t("docker.title")} hint={setsUp ? t("docker.hint") : t("docker.gone", { name: title })}>
      <List
        inset
        density="comfortable"
        aria-label={t("docker.title")}
        items={WAYS[platform].map((way) => ({
          id: way.guide,
          title: way.title,
          textValue: way.title,
          subtitle: way.address,
          date: <Icon icon={icons.openExternal} size="sm" />,
        }))}
        onOpen={(item) => void shell.localOpenGuide(item.id as Guide)}
      />
      <p className="mt-24 flex items-center justify-center gap-8 text-body text-fg-secondary">
        <Spinner size="sm" />
        {t("docker.looking")}
      </p>
      <Quiet>{cancel}</Quiet>
    </Stage>
  );
}

function Failed({
  t,
  locale,
  shell,
  platform,
  name,
  title,
  work,
  install,
  local,
  onPort,
  onLeave,
  onDelete,
}: Page & {
  name: string;
  title: string;
  work: Work;
  install: Install | undefined;
  local: Local;
  onPort: () => void;
  onLeave: () => void;
  onDelete: () => void;
}) {
  const [asked, setAsked] = useState(false);
  const { copied, copy } = useDetails(shell, name);
  const failure = work.failure;
  const { details } = failure ?? { details: undefined };

  const again = (port: number | null = work.port, stepsRead = false) => {
    if (asked) return;
    // It may be another install by now that has this name.
    if (work.action === "remove") return onDelete();
    setAsked(true);
    const task: Record<Exclude<Action, "remove">, () => Promise<void>> = {
      "set-up": () => shell.localSetUp(name, port, work.local_servers),
      start: () => shell.localStart(name),
      stop: () => shell.localStop(name),
      restart: () => shell.localRestart(name),
      update: () => shell.localUpdate(name, stepsRead),
      "local-servers": () => shell.localSetServers(name, work.local_servers),
    };
    void task[work.action]()
      .catch(() => undefined)
      .finally(() => setAsked(false));
  };
  const leave = () => void shell.localDismiss(name).finally(onLeave);

  const retry = (
    <Button fullWidth variant="primary" autoFocus={work.action !== "remove"} loading={asked} onClick={() => again()}>
      {t("problem.retry")}
    </Button>
  );
  const cancel = (
    <Button variant="quiet" onClick={leave}>
      {t(work.action === "update" ? "fail.steps.later" : "cancel")}
    </Button>
  );
  const logs = install && (
    <Button variant="quiet" onClick={() => void shell.localShowLog(name)}>
      {t("local.log")}
    </Button>
  );
  const guide = (which: Guide, label: TextKey) => (
    <Button variant="quiet" trailingIcon={icons.openExternal} onClick={() => void shell.localOpenGuide(which)}>
      {t(label)}
    </Button>
  );
  // The choice is saved and the gateway may not have it yet, which the list can't show.
  const notYet = work.notes.some((note) => note.reason === "local_servers_not_in_effect") ? t("fail.serversNotYet") : undefined;
  const plain = (mark: Mark, heading: TextKey, hint: string, more?: ReactNode) => (
    <Stage alert mark={mark} title={t(heading, { name: title })} hint={[hint, notYet].filter(Boolean).join("\n")}>
      {retry}
      <Quiet>
        {more}
        {cancel}
      </Quiet>
    </Stage>
  );

  switch (failure?.reason) {
    case "docker_not_allowed":
      return plain("blocked", "fail.notAllowed.title", t("fail.notAllowed"), guide("access", "fail.notAllowed.how"));
    case "docker_old":
      return plain("update", "fail.dockerOld.title", t("fail.updateIt", { engine: engineName(local.check?.engine) }));
    case "other_docker":
      return <OtherDocker t={t} name={title} details={failure.details} retry={retry} cancel={cancel} />;
    case "windows_containers":
      return plain("warning", "fail.windowsContainers.title", t("fail.windowsContainers"));
    case "compose_missing":
      return plain("warning", "fail.composeMissing.title", t("fail.composeMissing"), platform === "linux" ? guide("compose", "server.guide") : undefined);
    case "compose_old":
      return plain("update", "fail.composeOld.title", t("fail.updateIt", { engine: engineName(local.check?.engine) }));
    case "architecture":
      return (
        <Stage alert mark="blocked" title={t("fail.architecture.title")} hint={t("fail.architecture")}>
          <Quiet>{cancel}</Quiet>
        </Stage>
      );
    case "disk_full": {
      const { needed, free } = details ?? { needed: null, free: null };
      const hint =
        needed === null
          ? t("fail.disk")
          : free === null || free >= needed
            ? t("fail.disk.needed", { needed: size(needed, locale) })
            : t("fail.disk.missing", { needed: size(needed, locale), free: size(free, locale), missing: size(needed - free, locale) });
      return plain("database", "fail.disk.title", hint);
    }
    case "port_taken": {
      const taken = details?.port ?? install?.port ?? 0;
      const free = local.check?.port ?? null;
      // A set-up that stopped halfway left an install, but one that nobody uses yet.
      if (work.action !== "set-up" || (install && install.instance !== null))
        return (
          <Stage
            alert
            mark="insecure"
            title={t("fail.port.title", { port: taken })}
            hint={[t("fail.port.known", { name: title }), notYet].filter(Boolean).join("\n")}
          >
            {retry}
            <Quiet>{cancel}</Quiet>
          </Stage>
        );
      return (
        <Stage alert mark="insecure" title={t("fail.port.title", { port: taken })} hint={t("fail.port.new")}>
          {free !== null && free !== taken ? (
            <Button fullWidth variant="primary" autoFocus loading={asked} onClick={() => again(free)}>
              {t("fail.port.use", { port: free })}
            </Button>
          ) : (
            retry
          )}
          <Quiet>
            <Button variant="quiet" onClick={() => void shell.localDismiss(name).finally(onPort)}>
              {t("fail.port.choose")}
            </Button>
            {cancel}
          </Quiet>
        </Stage>
      );
    }
    case "release_unreachable":
    case "image_unreachable":
      return plain("offline", "fail.network.title", t("fail.network"));
    case "did_not_start":
      return plain("warning", "fail.start.title", t(partOf(details?.service ?? null)), logs);
    case "no_answer":
      return plain("time", "fail.noAnswer.title", t("fail.noAnswer"), logs);
    case "update_running":
      return plain("update", "fail.updating.title", t("fail.updating"));
    case "steps_by_hand":
      return (
        <Stage
          alert
          mark="list"
          title={details?.version ? t("fail.steps.title.version", { version: details.version }) : t("fail.steps.title")}
          hint={t("fail.steps")}
        >
          <Button fullWidth variant="primary" autoFocus trailingIcon={icons.openExternal} onClick={() => void shell.localOpenNotes(name)}>
            {t("fail.steps.read")}
          </Button>
          <Quiet>
            <Button variant="quiet" disabled={asked} onClick={() => again(undefined, true)}>
              {t("local.updateNow")}
            </Button>
            {cancel}
          </Quiet>
        </Stage>
      );
    default:
      if (!failure?.message) return plain("warning", work.action === "remove" ? "fail.delete.title" : "fail.halfway.title", t("fail.halfway"), logs);
      return (
        <Stage
          alert
          mark="warning"
          title={t(work.action === "remove" ? "fail.delete.title" : "fail.unknown.title", { name: title })}
          hint={[notYet, t("fail.unknown")].filter(Boolean).join("\n")}
        >
          <blockquote className="mb-16 max-h-220 overflow-y-auto rounded-card bg-fill-1 px-16 py-12 text-left text-body whitespace-pre-line select-text wrap-anywhere">
            {failure.hint ? `${failure.message}\n${failure.hint}` : failure.message}
          </blockquote>
          {retry}
          <Quiet>
            <Button variant="quiet" reserveLabels={[t("fail.copyDetails"), t("fail.copied")]} onClick={copy}>
              {t(copied ? "fail.copied" : "fail.copyDetails")}
            </Button>
            {logs}
            {cancel}
          </Quiet>
        </Stage>
      );
  }
}

const CONTEXT = /^[A-Za-z0-9][\w.+-]*$/;

function OtherDocker({ t, name, details, retry, cancel }: { t: Translate; name: string; details: Failure["details"]; retry: ReactNode; cancel: ReactNode }) {
  const { answers, holds } = details;
  // Two of the same kind differ only in Docker's own name for them.
  const same = answers?.engine === holds?.engine;
  const named = ({ engine, context }: Docker) => {
    const kind = engine === "engine" ? "Docker Engine" : engineName(engine);
    return same && context !== null ? `${kind} (${context})` : kind;
  };
  const context = holds?.context && CONTEXT.test(holds.context) ? holds.context : undefined;
  return (
    <Stage
      alert
      mark="warning"
      title={t("fail.otherDocker.title", { name })}
      hint={answers && holds ? t("fail.otherDocker.holds", { answers: named(answers), holds: named(holds) }) : t("fail.otherDocker")}
    >
      {context !== undefined && (
        <div className="mb-16">
          <CodeBlock wrap lang="text" code={`docker context use ${context}`} />
        </div>
      )}
      {retry}
      <Quiet>{cancel}</Quiet>
    </Stage>
  );
}

// The app writes the details itself, without what is nobody's business; the button only says that it did.
function useDetails(shell: Shell, name: string) {
  const [copied, setCopied] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const copy = () =>
    void shell.localCopyDetails(name).then(() => {
      setCopied(true);
      clearTimeout(timer.current);
      timer.current = setTimeout(() => setCopied(false), 1500);
    });
  return { copied, copy };
}

function partOf(service: string | null): TextKey {
  switch (service) {
    case "gateway":
      return "fail.start.gateway";
    case "console":
      return "fail.start.console";
    case "caddy":
      return "fail.start.caddy";
    case "postgres":
    case "clickhouse":
    case "valkey":
      return "fail.start.database";
    default:
      return "fail.start.part";
  }
}
